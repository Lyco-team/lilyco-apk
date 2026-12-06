use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

use lapk_core::{CreateNoteReq, EchoReq, NoteBook, RuntimeInfo};
use serde::Serialize;

use crate::router::ApiRouter;
use crate::store::NoteStore;
use crate::StaticFile;

const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;

/// 共享服务上下文（Rule of 4: 4 fields + 可选自定义路由表）。
pub struct ServerState {
    pub app_name: String,
    pub store: NoteStore,
    pub assets: &'static [StaticFile],
    pub platform: &'static str,
    pub custom: ApiRouter,
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    ok: bool,
    code: &'a str,
    message: &'a str,
}

/// 在给定地址（支持 `127.0.0.1:0` 自动分配空闲端口）启动后台 HTTP/1.1 本地服务，返回可访问 URL。
pub fn spawn_http(bind: &str, state: Arc<ServerState>) -> std::io::Result<SocketAddr> {
    let listener = TcpListener::bind(bind)?;
    let addr = listener.local_addr()?;
    thread::Builder::new()
        .name("lapk-http".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let st = Arc::clone(&state);
                let _ = thread::spawn(move || handle_connection(stream, &st));
            }
        })?;
    Ok(addr)
}

fn handle_connection(mut stream: TcpStream, state: &ServerState) {
    let Ok(cloned) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(cloned);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_path = parts.next().unwrap_or("/");
    let path = raw_path.split('?').next().unwrap_or("/");

    let mut content_len: usize = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    if content_len > MAX_BODY_BYTES {
        write_json(
            &mut stream,
            413,
            &ErrorBody {
                ok: false,
                code: "body_too_large",
                message: "请求体超过 16 MiB 上限",
            },
        );
        return;
    }
    let mut body = vec![0u8; content_len];
    if content_len > 0 && reader.read_exact(&mut body).is_err() {
        return;
    }

    dispatch(&mut stream, method, path, &body, state);
}

fn dispatch(stream: &mut TcpStream, method: &str, path: &str, body: &[u8], state: &ServerState) {
    if method == "OPTIONS" {
        write_raw(stream, 204, "text/plain", b"");
        return;
    }
    if let Some(handler) = state.custom.find(method, path) {
        let (status, bytes) = handler(body);
        write_raw(stream, status, "application/json; charset=utf-8", &bytes);
        return;
    }
    match (method, path) {
        ("GET", "/healthz") => write_raw(stream, 204, "text/plain", b""),
        ("GET", "/openapi.json") => write_raw(
            stream,
            200,
            "application/json; charset=utf-8",
            openapi_spec(&state.app_name, &state.custom).as_bytes(),
        ),
        ("GET", "/api/info") => {
            let info = RuntimeInfo {
                app: state.app_name.clone(),
                platform: state.platform.into(),
                arch: std::env::consts::ARCH.into(),
                no_std_core: true,
            };
            write_json(stream, 200, &info);
        }
        ("GET", "/api/notes") => write_json(stream, 200, &state.store.list()),
        ("POST", "/api/notes") => match serde_json::from_slice::<CreateNoteReq>(body) {
            Ok(req) => match state.store.add(req) {
                Ok(note) => write_json(stream, 201, &note),
                Err(msg) => write_json(
                    stream,
                    400,
                    &ErrorBody {
                        ok: false,
                        code: "invalid_input",
                        message: &msg,
                    },
                ),
            },
            Err(e) => write_json(
                stream,
                422,
                &ErrorBody {
                    ok: false,
                    code: "invalid_json",
                    message: &format!("强类型校验失败: {e}"),
                },
            ),
        },
        ("POST", "/api/echo") => match serde_json::from_slice::<EchoReq>(body) {
            Ok(req) => match NoteBook::echo(req) {
                Ok(resp) => write_json(stream, 200, &resp),
                Err(e) => write_json(
                    stream,
                    400,
                    &ErrorBody {
                        ok: false,
                        code: "invalid_input",
                        message: &e.to_string(),
                    },
                ),
            },
            Err(e) => write_json(
                stream,
                422,
                &ErrorBody {
                    ok: false,
                    code: "invalid_json",
                    message: &format!("强类型校验失败: {e}"),
                },
            ),
        },
        ("DELETE", p) if p.starts_with("/api/notes/") => {
            let id_str = p.trim_start_matches("/api/notes/");
            match id_str.parse::<u64>() {
                Ok(id) => match state.store.remove(id) {
                    Ok(note) => write_json(stream, 200, &note),
                    Err(msg) => write_json(
                        stream,
                        404,
                        &ErrorBody {
                            ok: false,
                            code: "not_found",
                            message: &msg,
                        },
                    ),
                },
                Err(_) => write_json(
                    stream,
                    400,
                    &ErrorBody {
                        ok: false,
                        code: "invalid_id",
                        message: "笔记 ID 必须为无符号整数",
                    },
                ),
            }
        }
        ("GET", p) => serve_static(stream, p, state.assets),
        _ => write_json(
            stream,
            404,
            &ErrorBody {
                ok: false,
                code: "not_found",
                message: "接口不存在",
            },
        ),
    }
}

fn serve_static(stream: &mut TcpStream, path: &str, assets: &'static [StaticFile]) {
    let target = if path == "/" { "/index.html" } else { path };
    if let Some(file) = assets.iter().find(|f| f.path == target) {
        write_raw(stream, 200, file.content_type, file.bytes);
        return;
    }
    write_json(
        stream,
        404,
        &ErrorBody {
            ok: false,
            code: "not_found",
            message: "静态资源不存在",
        },
    );
}

fn write_json<T: Serialize>(stream: &mut TcpStream, status: u16, body: &T) {
    let bytes = serde_json::to_vec(body).unwrap_or_else(|_| b"{\"ok\":false}".to_vec());
    write_raw(stream, status, "application/json; charset=utf-8", &bytes);
}

fn write_raw(stream: &mut TcpStream, status: u16, content_type: &str, body: &[u8]) {
    let reason = match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        413 => "Payload Too Large",
        422 => "Unprocessable Entity",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Methods: GET, POST, DELETE, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    if !body.is_empty() {
        let _ = stream.write_all(body);
    }
}

fn openapi_spec(title: &str, custom: &ApiRouter) -> String {
    let mut paths = serde_json::Map::new();
    paths.insert(
        "/healthz".into(),
        serde_json::json!({ "get": { "summary": "存活检查" } }),
    );
    paths.insert(
        "/api/info".into(),
        serde_json::json!({ "get": { "summary": "运行时平台与 no_std 核心信息" } }),
    );
    for r in custom.entries() {
        let key = r.method.to_lowercase();
        let entry = paths
            .entry(r.path.clone())
            .or_insert_with(|| serde_json::json!({}));
        if let Some(obj) = entry.as_object_mut() {
            obj.insert(key, serde_json::json!({ "summary": "自定义业务端点" }));
        }
    }
    serde_json::json!({
        "openapi": "3.1.0",
        "info": { "title": title, "version": "0.1.0" },
        "paths": paths
    })
    .to_string()
}

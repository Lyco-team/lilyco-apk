//! Android `cdylib` JNI 入口与本机无头 OpenAPI/REST 运行时。

mod http;
mod router;
mod store;

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use http::{spawn_http, ServerState};
pub use router::ApiRouter;
use store::NoteStore;

/// 前端静态资源条目（后端零 UI 硬拼，独立 `web/` 文件在编译或构建时注入）。
#[derive(Debug, Clone, Copy)]
pub struct StaticFile {
    pub path: &'static str,
    pub content_type: &'static str,
    pub bytes: &'static [u8],
}

/// 启动本地 loopback 服务（内置演示接口）。
pub fn start_server(
    app_name: impl Into<String>,
    bind: &str,
    data_dir: &Path,
    assets: &'static [StaticFile],
) -> std::io::Result<SocketAddr> {
    start_with_router(app_name, bind, data_dir, assets, ApiRouter::new())
}

/// 启动本地 loopback 服务并挂载外部开发者自定义 [`ApiRouter`]。
pub fn start_with_router(
    app_name: impl Into<String>,
    bind: &str,
    data_dir: &Path,
    assets: &'static [StaticFile],
    custom: ApiRouter,
) -> std::io::Result<SocketAddr> {
    let platform = if cfg!(target_os = "android") {
        "android-cdylib"
    } else {
        std::env::consts::OS
    };
    let state = Arc::new(ServerState {
        app_name: app_name.into(),
        store: NoteStore::open(data_dir),
        assets,
        platform,
        custom,
    });
    spawn_http(bind, state)
}

/// 在 Android `cdylib` 内供 `org.lilyco.shell.WebViewActivity.nativeStart` 调用的通用启动器。
#[cfg(target_os = "android")]
pub fn android_native_start<'local>(
    env: jni::JNIEnv<'local>,
    files_dir: jni::objects::JString<'local>,
    app_name: &str,
    assets: &'static [StaticFile],
) -> jni::sys::jstring {
    android_native_start_with_router(env, files_dir, app_name, assets, ApiRouter::new())
}

/// 在 Android `cdylib` 内启动自定义 [`ApiRouter`] 的通用入口。
#[cfg(target_os = "android")]
pub fn android_native_start_with_router<'local>(
    mut env: jni::JNIEnv<'local>,
    files_dir: jni::objects::JString<'local>,
    app_name: &str,
    assets: &'static [StaticFile],
    custom: ApiRouter,
) -> jni::sys::jstring {
    let dir_str: String = env
        .get_string(&files_dir)
        .map(|s| s.into())
        .unwrap_or_else(|_| "/data/local/tmp".to_string());
    let url = match start_with_router(app_name, "127.0.0.1:0", Path::new(&dir_str), assets, custom)
    {
        Ok(addr) => format!("http://{addr}/"),
        Err(_) => String::new(),
    };
    env.new_string(url)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

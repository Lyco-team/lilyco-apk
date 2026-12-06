use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde::Serialize;

/// 自定义路由处理函数：接收原始请求体，返回 `(HTTP 状态码, JSON 字节)`。
pub type RouteHandler = Arc<dyn Fn(&[u8]) -> (u16, Vec<u8>) + Send + Sync + 'static>;

pub struct RouteEntry {
    pub method: &'static str,
    pub path: String,
    pub handler: RouteHandler,
}

/// 面向外部开发者的强类型轻量 HTTP 路由器（零宏、固定 Fn 签名、100% 编译器推导）。
///
/// ```
/// use lapk_runtime::ApiRouter;
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Echo { msg: String }
///
/// let _router = ApiRouter::new()
///     .get("/api/ping", || Ok("pong"))
///     .post("/api/echo", |req: Echo| Ok(req.msg));
/// ```
#[derive(Default)]
pub struct ApiRouter {
    routes: Vec<RouteEntry>,
}

impl ApiRouter {
    pub fn new() -> Self {
        Self { routes: Vec::new() }
    }

    /// 注册强类型 `GET` 端点（返回值自动序列化为 JSON）。
    pub fn get<O, F>(mut self, path: impl Into<String>, f: F) -> Self
    where
        O: Serialize + 'static,
        F: Fn() -> Result<O, String> + Send + Sync + 'static,
    {
        let handler: RouteHandler = Arc::new(move |_| match f() {
            Ok(out) => serialize_ok(200, &out),
            Err(msg) => serialize_err(400, "bad_request", &msg),
        });
        self.routes.push(RouteEntry {
            method: "GET",
            path: path.into(),
            handler,
        });
        self
    }

    /// 注册强类型 `POST` JSON 端点（入参由编译器从 `f` 签名自动推导）。
    pub fn post<I, O, F>(mut self, path: impl Into<String>, f: F) -> Self
    where
        I: DeserializeOwned + 'static,
        O: Serialize + 'static,
        F: Fn(I) -> Result<O, String> + Send + Sync + 'static,
    {
        let handler: RouteHandler = Arc::new(move |body| match serde_json::from_slice::<I>(body) {
            Ok(req) => match f(req) {
                Ok(out) => serialize_ok(200, &out),
                Err(msg) => serialize_err(400, "bad_request", &msg),
            },
            Err(e) => serialize_err(422, "invalid_json", &format!("强类型校验失败: {e}")),
        });
        self.routes.push(RouteEntry {
            method: "POST",
            path: path.into(),
            handler,
        });
        self
    }

    pub(crate) fn find(&self, method: &str, path: &str) -> Option<&RouteHandler> {
        self.routes
            .iter()
            .find(|r| r.method == method && r.path == path)
            .map(|r| &r.handler)
    }

    pub(crate) fn entries(&self) -> &[RouteEntry] {
        &self.routes
    }
}

fn serialize_ok<T: Serialize>(status: u16, value: &T) -> (u16, Vec<u8>) {
    match serde_json::to_vec(value) {
        Ok(bytes) => (status, bytes),
        Err(e) => serialize_err(500, "serialize_error", &e.to_string()),
    }
}

fn serialize_err(status: u16, code: &str, message: &str) -> (u16, Vec<u8>) {
    let body = serde_json::json!({
        "ok": false,
        "code": code,
        "message": message,
    });
    (status, body.to_string().into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct AddReq {
        a: i64,
        b: i64,
    }

    #[test]
    fn custom_router_dispatches_get_and_typed_post() {
        let router = ApiRouter::new()
            .get("/api/ping", || Ok("pong"))
            .post("/api/add", |req: AddReq| Ok(req.a + req.b));

        let (code, body) = router.find("GET", "/api/ping").expect("ping")(b"");
        assert_eq!(code, 200);
        assert_eq!(body, br#""pong""#);

        let (code, body) = router.find("POST", "/api/add").expect("add")(br#"{"a":2,"b":3}"#);
        assert_eq!(code, 200);
        assert_eq!(body, b"5");

        let (code, _) = router.find("POST", "/api/add").expect("add")(br#"{"a":2,"extra":1}"#);
        assert_eq!(code, 422);
    }
}

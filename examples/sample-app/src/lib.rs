use lapk_runtime::StaticFile;

/// 独立 `web/` 前端静态文件（前后端职责隔离，此处仅打包静态文件字节）。
pub const WEB_ASSETS: &[StaticFile] = &[
    StaticFile {
        path: "/index.html",
        content_type: "text/html; charset=utf-8",
        bytes: include_bytes!("../../../web/index.html"),
    },
    StaticFile {
        path: "/style.css",
        content_type: "text/css; charset=utf-8",
        bytes: include_bytes!("../../../web/style.css"),
    },
    StaticFile {
        path: "/app.js",
        content_type: "text/javascript; charset=utf-8",
        bytes: include_bytes!("../../../web/app.js"),
    },
];

pub const APP_NAME: &str = "Lilyco Rust App";

/// Android WebView 通用壳调用的唯一 JNI 入口（零手写 Java / Kotlin）。
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_lilyco_shell_WebViewActivity_nativeStart<'local>(
    env: jni::JNIEnv<'local>,
    _class: jni::objects::JClass<'local>,
    files_dir: jni::objects::JString<'local>,
    _cache_dir: jni::objects::JString<'local>,
) -> jni::sys::jstring {
    lapk_runtime::android_native_start(env, files_dir, APP_NAME, WEB_ASSETS)
}

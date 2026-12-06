use std::fs;
use std::path::{Path, PathBuf};

use crate::build_cmd::CliError;

const APP_CARGO_TOML: &str = r#"[package]
name = "@NAME@"
version = "0.1.0"
edition = "2021"

[lib]
name = "app"
crate-type = ["cdylib", "rlib"]

[dependencies]
lapk-runtime = { git = "https://github.com/Lyco-team/lilyco-apk.git" }

[target.'cfg(target_os = "android")'.dependencies]
jni = "0.21"
"#;

const APP_LAPK_TOML: &str = r#"[app]
package = "org.lilyco.@PKG@"
label = "@LABEL@"
version_code = 1
version_name = "0.1.0"

[build]
crate_dir = "."
lib_name = "app"
web_dir = "web"
output = "dist/@NAME@.apk"

[android]
min_sdk = 24
target_sdk = 34
abis = ["x86_64", "arm64-v8a"]
"#;

const APP_LIB_RS: &str = r#"use lapk_runtime::StaticFile;

pub const WEB_ASSETS: &[StaticFile] = &[StaticFile {
    path: "/index.html",
    content_type: "text/html; charset=utf-8",
    bytes: include_bytes!("../web/index.html"),
}];

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_lilyco_shell_WebViewActivity_nativeStart<'local>(
    env: jni::JNIEnv<'local>,
    _class: jni::objects::JClass<'local>,
    files_dir: jni::objects::JString<'local>,
    _cache_dir: jni::objects::JString<'local>,
) -> jni::sys::jstring {
    lapk_runtime::android_native_start(env, files_dir, "@LABEL@", WEB_ASSETS)
}
"#;

const APP_WEB_HTML: &str = r#"<!doctype html>
<html lang="zh-CN">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<title>@LABEL@</title>
<body style="font-family:system-ui,sans-serif;background:#111;color:#f4ede2;padding:24px">
  <h1>@LABEL@</h1>
  <p id="status">正在连接 Rust cdylib…</p>
  <script>
    fetch("/api/info").then(r=>r.json()).then(d=>{
      document.getElementById("status").textContent = `${d.app} · ${d.platform} (${d.arch}) · no_std=${d.no_std_core}`;
    });
  </script>
</body>
</html>
"#;

pub fn scaffold_project(name: &str, parent: &Path) -> Result<PathBuf, CliError> {
    let clean = name.trim();
    if clean.is_empty()
        || !clean
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(CliError::Core(lapk_core::CoreError::InvalidInput(
            "应用名需为小写字母/数字/连字符".into(),
        )));
    }
    let dir = parent.join(clean);
    if dir.exists() {
        return Err(CliError::Command {
            cmd: "lapk new".into(),
            reason: format!("目录 {} 已存在，拒绝覆盖", dir.display()),
        });
    }
    let pkg = clean.replace('-', "_");
    let sub = |t: &str| {
        t.replace("@NAME@", clean)
            .replace("@PKG@", &pkg)
            .replace("@LABEL@", clean)
    };
    let files = [
        (dir.join("Cargo.toml"), sub(APP_CARGO_TOML)),
        (dir.join("lapk.toml"), sub(APP_LAPK_TOML)),
        (dir.join("src/lib.rs"), sub(APP_LIB_RS)),
        (dir.join("web/index.html"), sub(APP_WEB_HTML)),
    ];
    for (path, content) in files {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p).map_err(|source| CliError::ReadConfig {
                path: p.display().to_string(),
                source,
            })?;
        }
        fs::write(&path, content).map_err(|source| CliError::ReadConfig {
            path: path.display().to_string(),
            source,
        })?;
    }
    Ok(dir)
}

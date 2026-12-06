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
lapk-runtime = "0.1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"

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
abis = ["arm64-v8a", "x86_64"]
"#;

const APP_LIB_RS: &str = r#"use lapk_runtime::{ApiRouter, StaticFile};
use serde::{Deserialize, Serialize};

pub const WEB_ASSETS: &[StaticFile] = &[StaticFile {
    path: "/index.html",
    content_type: "text/html; charset=utf-8",
    bytes: include_bytes!("../web/index.html"),
}];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GreetReq {
    name: String,
}

#[derive(Serialize)]
struct GreetResp {
    greeting: String,
}

/// 在这里注册你的强类型 Rust API（桌面与 Android cdylib 共用）。
pub fn router() -> ApiRouter {
    ApiRouter::new().post("/api/greet", |req: GreetReq| {
        let name = req.name.trim();
        if name.is_empty() {
            return Err("name 不能为空".into());
        }
        Ok(GreetResp {
            greeting: format!("Hello from Rust cdylib, {name}!"),
        })
    })
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_org_lilyco_shell_WebViewActivity_nativeStart<'local>(
    env: jni::JNIEnv<'local>,
    _class: jni::objects::JClass<'local>,
    files_dir: jni::objects::JString<'local>,
    _cache_dir: jni::objects::JString<'local>,
) -> jni::sys::jstring {
    lapk_runtime::android_native_start_with_router(env, files_dir, "@LABEL@", WEB_ASSETS, router())
}
"#;

const APP_WEB_PACKAGE_JSON: &str = r#"{
  "name": "@NAME@-web",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "tsc --noEmit && vite build",
    "gen:api": "openapi-typescript http://127.0.0.1:4820/openapi.json -o src/api.d.ts"
  },
  "dependencies": {
    "zod": "^3.24.2"
  },
  "devDependencies": {
    "openapi-typescript": "^7.6.0",
    "typescript": "^5.7.0",
    "vite": "^6.0.0"
  }
}
"#;

const APP_WEB_SCHEMA_TS: &str = r#"import { z } from "zod";

/** 与 Rust 侧 #[serde(deny_unknown_fields)] 双向对齐的运行时契约 */
export const RuntimeInfoSchema = z
  .object({
    app: z.string(),
    platform: z.string(),
    arch: z.string(),
    no_std_core: z.boolean(),
  })
  .strict();

export const GreetReqSchema = z
  .object({
    name: z.string().trim().min(1, "名字不能为空").max(64, "名字过长"),
  })
  .strict();

export const GreetRespSchema = z
  .object({
    greeting: z.string(),
  })
  .strict();

export type RuntimeInfo = z.infer<typeof RuntimeInfoSchema>;
export type GreetReq = z.infer<typeof GreetReqSchema>;
export type GreetResp = z.infer<typeof GreetRespSchema>;
"#;

const APP_WEB_MAIN_TS: &str = r#"import { GreetReqSchema, GreetRespSchema, RuntimeInfoSchema } from "./schema";

async function postJson<T>(url: string, payload: unknown, outSchema: { parse: (v: unknown) => T }): Promise<T> {
  const res = await fetch(url, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  const data: unknown = await res.json();
  if (!res.ok) throw new Error(String((data as { message?: string })?.message ?? `HTTP ${res.status}`));
  return outSchema.parse(data);
}

async function boot() {
  const statusEl = document.getElementById("status")!;
  const outEl = document.getElementById("out")!;
  const form = document.getElementById("f") as HTMLFormElement;
  const input = document.getElementById("name") as HTMLInputElement;

  const info = RuntimeInfoSchema.parse(await (await fetch("/api/info")).json());
  statusEl.textContent = `${info.app} · ${info.platform} (${info.arch}) · no_std=${info.no_std_core}`;

  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    try {
      const req = GreetReqSchema.parse({ name: input.value });
      const resp = await postJson("/api/greet", req, GreetRespSchema);
      outEl.textContent = resp.greeting;
    } catch (err) {
      outEl.textContent = err instanceof Error ? err.message : String(err);
    }
  });
}

void boot();
"#;

const APP_WEB_HTML: &str = r#"<!doctype html>
<html lang="zh-CN">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<title>@LABEL@</title>
<body style="font-family:system-ui,sans-serif;background:#111;color:#f4ede2;padding:24px">
  <h1>@LABEL@</h1>
  <p id="status">正在连接 Rust cdylib…</p>
  <form id="f" style="display:flex;gap:8px;margin-top:16px">
    <input id="name" placeholder="输入名字" required style="min-height:44px;font-size:16px;padding:0 12px;border-radius:8px;border:1px solid #444;background:#1d1b1b;color:#f4ede2;flex:1">
    <button style="min-height:44px;padding:0 18px;border-radius:8px;border:0;background:#e3b384;color:#231810;font-weight:700">调用 Rust</button>
  </form>
  <pre id="out" style="margin-top:12px"></pre>
  <script type="module" src="/src/main.ts"></script>
</body>
</html>
"#;

const APP_ANDROID_CI: &str = r#"name: Build Android APK

on:
  push:
    branches: [main]
  workflow_dispatch:

jobs:
  apk:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          targets: aarch64-linux-android,x86_64-linux-android
      - name: Install lapk via cargo-binstall
        uses: cargo-bins/cargo-binstall@main
      - run: cargo binstall --no-confirm lapk-cli
      - name: Build signed APK (Zero JDK / Zero Gradle)
        run: lapk build --config lapk.toml --release
      - uses: actions/upload-artifact@v4
        with:
          name: @NAME@-apk
          path: dist/@NAME@.apk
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
        (dir.join("web/package.json"), sub(APP_WEB_PACKAGE_JSON)),
        (dir.join("web/index.html"), sub(APP_WEB_HTML)),
        (dir.join("web/src/schema.ts"), sub(APP_WEB_SCHEMA_TS)),
        (dir.join("web/src/main.ts"), sub(APP_WEB_MAIN_TS)),
        (
            dir.join(".github/workflows/android.yml"),
            sub(APP_ANDROID_CI),
        ),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaffolds_custom_router_zod_frontend_and_cloud_ci() {
        let dir = std::env::temp_dir().join("lapk-scaffold-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        let out = scaffold_project("my-demo", &dir).expect("scaffold ok");
        assert!(out.join("Cargo.toml").is_file());
        assert!(out.join("lapk.toml").is_file());
        assert!(out.join("src/lib.rs").is_file());
        assert!(out.join("web/package.json").is_file());
        assert!(out.join("web/src/schema.ts").is_file());
        assert!(out.join("web/src/main.ts").is_file());
        assert!(out.join(".github/workflows/android.yml").is_file());
        let cargo = fs::read_to_string(out.join("Cargo.toml")).expect("read cargo");
        assert!(cargo.contains("lapk-runtime = \"0.1\""));
        assert!(!cargo.contains("git ="));
        let schema = fs::read_to_string(out.join("web/src/schema.ts")).expect("read schema");
        assert!(schema.contains("from \"zod\""));
        assert!(schema.contains(".strict()"));
        let _ = fs::remove_dir_all(&dir);
    }
}

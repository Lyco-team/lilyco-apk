# lilyco-apk (`lapk`)

**不装 JDK / Gradle / Android Studio 的纯 Rust Android APK 脚手架**：底层 `#![no_std]` 核心 + `cdylib` 动态库 + 本地 Rust HTTP/OpenAPI 服务 + 通用 WebView 承载任意现代前端（React / Vue / Svelte / 原生 HTML）。

## 1. 安装 `lapk`（支持 `cargo binstall` 秒装）

```bash
# 推荐：预编译二进制秒装（发版 v* tag 后可用）
cargo binstall --git https://github.com/Lyco-team/lilyco-apk lapk-cli

# 或源码安装
cargo install --git https://github.com/Lyco-team/lilyco-apk.git lapk-cli
```

## 2. 创建你的零 Java Android 应用

```bash
lapk new my-app
cd my-app
```

生成的项目包含：
- `src/lib.rs`：用 `ApiRouter::new().post("/api/greet", ...)` 注册你自己的强类型 Rust API（零宏、100% 编译器推导）
- `web/index.html`：独立前端（可随时替换成 Vite + React / Vue / OpenUI，把产物放 `web/` 即可）
- `lapk.toml`：包名、应用名、版本号、目标 ABI 外置配置
- `.github/workflows/android.yml`：**即使本机没装 NDK**，push 到 GitHub 也能自动产出签名 APK

## 3. 本机构建 & 装上手机 / Waydroid

只需添加 Rust Android 目标 + 解压一份 Android NDK（无需 JDK / Gradle / Android Studio）：

```bash
rustup target add aarch64-linux-android x86_64-linux-android
export ANDROID_NDK_HOME=/path/to/android-ndk-r27d

# 检查环境
lapk doctor

# 纯 Rust 编译 cdylib + 16 KiB 对齐 + V2/V3 签名，直接产出 ~600 KB APK
lapk build --config lapk.toml --release

# 一条命令安装并启动到手机或 Waydroid
lapk run --config lapk.toml --release --serial <设备ID>
```

## 仓库架构

- **`crates/lapk-core`**（`#![no_std]` + `alloc`）：纯领域模型与强类型配置校验
- **`crates/lapk-packer`**：基于 `rust-apk` + `rcgen` 的纯 Rust APK 打包、二进制 AXML、16 KiB 对齐与 V2/V3 签名引擎，内嵌 5.4 KB 通用 WebView 壳（`shell.dex`）
- **`crates/lapk-runtime`**：轻量 loopback HTTP/1.1 + OpenAPI 3.1 + `ApiRouter` + Android JNI `nativeStart` 桥接
- **`crates/lapk-cli`**（`lapk`）：脚手架与打包 CLI（内置 `[package.metadata.binstall]`）
- **`examples/sample-app` + `web/`**：实机验收样板（支持 `cargo run -p sample-app` 桌面预览）

## License

Dual-licensed under MIT OR Apache-2.0.

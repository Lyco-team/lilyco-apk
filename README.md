# lilyco-apk (`lapk`)

**不装 JDK / Gradle / Android Studio 的纯 Rust Android APK 脚手架**：底层 `#![no_std]` 核心 + `cdylib` 动态库 + 本地 Rust HTTP/OpenAPI 服务 + 通用 WebView 承载任意现代前端。

## 核心架构

- **`crates/lapk-core` (`#![no_std]` + `alloc`)**：纯领域模型、强类型配置校验（`#[serde(deny_unknown_fields)]`）与业务逻辑，可跨 Android `cdylib`、Linux 桌面、WASM、嵌入式复用。
- **`crates/lapk-packer`**：基于 `rust-apk` + `rcgen` 的 100% 纯 Rust APK 打包、二进制 AXML 编译、16 KiB ELF 对齐、APK Signature Scheme v2/v3 签名与验签引擎，内嵌 5.4 KB 一次性预编译通用 WebView 壳（`shell.dex`）。
- **`crates/lapk-runtime`**：轻量 Rust loopback HTTP/1.1 + OpenAPI 3.1 运行时与 Android JNI `nativeStart` 桥接（断电原子落盘、零 UI 硬拼）。
- **`crates/lapk-cli` (`lapk`)**：`lapk doctor` / `lapk new` / `lapk build` / `lapk run`。
- **`examples/sample-app` + `web/`**：真实样板 `cdylib` (`libapp.so`) 与独立响应式前端。

## 快速上手

```bash
# 1. 检查 NDK 与 Waydroid / ADB 环境
cargo run -p lapk-cli -- doctor

# 2. 纯 Rust 编译 cdylib + 打包 + v2/v3 签名（无需 JDK / Gradle / Android Studio）
cargo run -p lapk-cli -- build --config config/lapk.toml --release

# 3. 直接安装并启动到本机 Waydroid
cargo run -p lapk-cli -- run --config config/lapk.toml --release --serial 192.168.240.112:5555

# 4. 平时 95% 开发可在 Linux 桌面热调（无需连手机）
cargo run -p sample-app
```

## License

Dual-licensed under MIT OR Apache-2.0.

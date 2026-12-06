use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use lapk_core::{LapkConfig, TargetAbi};
use lapk_packer::{pack_apk, NativeInput, PackError, PackOutcome, PackRequest};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CliError {
    #[error("读取配置文件 {path} 失败: {source}")]
    ReadConfig {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("解析 TOML 失败: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("配置校验失败: {0}")]
    Core(#[from] lapk_core::CoreError),
    #[error("打包失败: {0}")]
    Pack(#[from] PackError),
    #[error("未找到 Android NDK，请设置 ANDROID_NDK_HOME 或 ANDROID_HOME")]
    MissingNdk,
    #[error("外部命令执行失败 ({cmd}): {reason}")]
    Command { cmd: String, reason: String },
}

pub fn load_config(path: &Path) -> Result<LapkConfig, CliError> {
    let raw = fs::read_to_string(path).map_err(|source| CliError::ReadConfig {
        path: path.display().to_string(),
        source,
    })?;
    let cfg: LapkConfig = toml::from_str(&raw)?;
    cfg.validate()?;
    Ok(cfg)
}

pub fn find_ndk_root() -> Result<PathBuf, CliError> {
    for var in ["ANDROID_NDK_HOME", "ANDROID_NDK_ROOT", "NDK_HOME"] {
        if let Ok(val) = env::var(var) {
            let p = PathBuf::from(val);
            if p.join("toolchains").is_dir() {
                return Ok(p);
            }
        }
    }
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Ok(sdk) = env::var(var) {
            let ndk_dir = PathBuf::from(sdk).join("ndk");
            if let Ok(entries) = fs::read_dir(&ndk_dir) {
                let mut candidates: Vec<PathBuf> = entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.join("toolchains").is_dir())
                    .collect();
                candidates.sort();
                if let Some(latest) = candidates.pop() {
                    return Ok(latest);
                }
            }
        }
    }
    Err(CliError::MissingNdk)
}

pub fn ndk_linker(ndk: &Path, abi: TargetAbi, min_sdk: u32) -> Result<PathBuf, CliError> {
    let host_tag = if cfg!(target_os = "macos") {
        "darwin-x86_64"
    } else if cfg!(target_os = "windows") {
        "windows-x86_64"
    } else {
        "linux-x86_64"
    };
    let bin = ndk
        .join("toolchains/llvm/prebuilt")
        .join(host_tag)
        .join("bin");
    let clang_name = format!("{}{min_sdk}-clang", abi.ndk_clang_prefix());
    let linker = bin.join(&clang_name);
    if linker.is_file() {
        return Ok(linker);
    }
    Err(CliError::Command {
        cmd: clang_name,
        reason: format!("未在 {} 找到 NDK clang 链接器", bin.display()),
    })
}

pub fn build_apk(
    config_path: &Path,
    release: bool,
    abi_override: Option<TargetAbi>,
) -> Result<PackOutcome, CliError> {
    let cfg = load_config(config_path)?;
    let root = config_path
        .parent()
        .and_then(|p| {
            if p.ends_with("config") {
                p.parent()
            } else {
                Some(p)
            }
        })
        .unwrap_or_else(|| Path::new("."));
    let ndk = find_ndk_root()?;
    let abis = abi_override
        .map(|a| vec![a])
        .unwrap_or_else(|| cfg.android.abis.clone());

    let mut natives = Vec::with_capacity(abis.len());
    for abi in abis {
        let so_path = compile_cdylib(root, &cfg, &ndk, abi, release)?;
        natives.push(NativeInput { abi, so_path });
        let jni_dir = root.join("jniLibs").join(abi.android_abi());
        if let Ok(entries) = fs::read_dir(&jni_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("so") {
                    natives.push(NativeInput { abi, so_path: path });
                }
            }
        }
    }

    let output = root.join(&cfg.build.output);
    let web_dir = root.join(&cfg.build.web_dir);
    let key_pem = root.join("dist/debug-signing.pem");
    let outcome = pack_apk(
        &PackRequest {
            config: cfg,
            natives,
            web_dir: web_dir.is_dir().then_some(web_dir),
            key_pem,
        },
        &output,
    )?;
    Ok(outcome)
}

fn compile_cdylib(
    root: &Path,
    cfg: &LapkConfig,
    ndk: &Path,
    abi: TargetAbi,
    release: bool,
) -> Result<PathBuf, CliError> {
    let linker = ndk_linker(ndk, abi, cfg.android.min_sdk)?;
    let target = abi.rust_target();
    let target_upper = target.to_uppercase().replace('-', "_");
    let target_lower = target.replace('-', "_");
    let env_key = format!("CARGO_TARGET_{target_upper}_LINKER");
    let rustflags_key = format!("CARGO_TARGET_{target_upper}_RUSTFLAGS");
    let manifest = root.join(&cfg.build.crate_dir).join("Cargo.toml");

    let mut cmd = Command::new("cargo");
    cmd.args([
        "build",
        "--manifest-path",
        &manifest.to_string_lossy(),
        "--target",
        target,
        "--lib",
    ]);
    if release {
        cmd.arg("--release");
    }
    cmd.env(&env_key, &linker);
    cmd.env(&rustflags_key, "-C link-arg=-Wl,-z,max-page-size=16384");
    cmd.env(format!("CC_{target_lower}"), &linker);
    if let Some(bin_dir) = linker.parent() {
        let ar = bin_dir.join("llvm-ar");
        if ar.is_file() {
            cmd.env(format!("AR_{target_lower}"), ar);
        }
    }

    let status = cmd.status().map_err(|e| CliError::Command {
        cmd: "cargo build".into(),
        reason: e.to_string(),
    })?;
    if !status.success() {
        return Err(CliError::Command {
            cmd: format!("cargo build --target {target}"),
            reason: format!("退出码 {:?}", status.code()),
        });
    }

    let profile = if release { "release" } else { "debug" };
    let target_dir = env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| root.join("target"));
    let so = target_dir
        .join(target)
        .join(profile)
        .join(format!("lib{}.so", cfg.build.lib_name));
    Ok(so)
}

pub fn install_and_launch(apk: &Path, package: &str, serial: Option<&str>) -> Result<(), CliError> {
    run_adb(serial, &["install", "-r", &apk.to_string_lossy()])?;
    let component = format!("{package}/org.lilyco.shell.WebViewActivity");
    run_adb(serial, &["shell", "am", "start", "-n", &component])?;
    Ok(())
}

fn run_adb(serial: Option<&str>, args: &[&str]) -> Result<(), CliError> {
    let mut cmd = Command::new("adb");
    if let Some(s) = serial {
        cmd.args(["-s", s]);
    }
    cmd.args(args);
    let status = cmd.status().map_err(|e| CliError::Command {
        cmd: "adb".into(),
        reason: e.to_string(),
    })?;
    if !status.success() {
        return Err(CliError::Command {
            cmd: format!("adb {}", args.join(" ")),
            reason: format!("退出码 {:?}", status.code()),
        });
    }
    Ok(())
}

//! 纯 Rust Android APK 打包、对齐与 v2/v3 签名引擎（零 JDK / 零 Gradle / 零 aapt2 / 零 apksigner）。

use std::fs;
use std::path::{Path, PathBuf};

use apk::prelude::*;
use lapk_core::{LapkConfig, TargetAbi};
use thiserror::Error;

/// 内嵌一次性预编译的通用 WebView 宿主 DEX（~5.4 KB，应用开发者永不接触 Java）。
const SHELL_DEX: &[u8] = include_bytes!("../assets/shell.dex");

/// 打包期结构化错误（严禁吞错与 `.unwrap()`）。
#[derive(Debug, Error)]
pub enum PackError {
    #[error("配置校验失败: {0}")]
    Config(#[from] lapk_core::CoreError),
    #[error("APK 构建/签名失败: {0}")]
    Apk(#[from] apk::Error),
    #[error("证书生成失败: {0}")]
    Cert(String),
    #[error("IO 错误 ({path}): {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("缺少原生动态库: {0}")]
    MissingLib(String),
}

/// 单个 ABI 及其已编译好的 `lib*.so` 路径。
#[derive(Debug, Clone)]
pub struct NativeInput {
    pub abi: TargetAbi,
    pub so_path: PathBuf,
}

/// 打包入参（Rule of 4: 4 fields）。
#[derive(Debug, Clone)]
pub struct PackRequest {
    pub config: LapkConfig,
    pub natives: Vec<NativeInput>,
    pub web_dir: Option<PathBuf>,
    pub key_pem: PathBuf,
}

/// 打包成功摘要（Rule of 4: 3 fields）。
#[derive(Debug, Clone)]
pub struct PackOutcome {
    pub apk_path: PathBuf,
    pub bytes: u64,
    pub schemes: String,
}

/// 纯 Rust 打包、16 KiB 对齐、v2/v3 签名并自检输出 APK。
pub fn pack_apk(req: &PackRequest, output: &Path) -> Result<PackOutcome, PackError> {
    req.config.validate()?;
    if req.natives.is_empty() {
        return Err(PackError::MissingLib(
            "至少需要提供一个 ABI 的 cdylib".into(),
        ));
    }

    let manifest_xml = build_manifest_xml(&req.config);
    let manifest = Manifest::parse(&manifest_xml)?;

    let vcode = VersionCode::try_new(req.config.app.version_code)
        .map_err(|e| PackError::Cert(e.to_string()))?;
    let min_sdk = ApiLevel::try_new(req.config.android.min_sdk)
        .map_err(|e| PackError::Cert(e.to_string()))?;
    let target_sdk = ApiLevel::try_new(req.config.android.target_sdk)
        .map_err(|e| PackError::Cert(e.to_string()))?;
    let internet = PermissionName::try_new("android.permission.INTERNET")
        .map_err(|e| PackError::Cert(e.to_string()))?;

    let mut builder = ApkBuilder::new(manifest);
    builder
        .label(req.config.app.label.clone())
        .version(vcode, &req.config.app.version_name)
        .min_sdk(min_sdk)
        .target_sdk(target_sdk)
        .permission(internet)
        .dex(SHELL_DEX.to_vec());

    for native in &req.natives {
        if !native.so_path.is_file() {
            return Err(PackError::MissingLib(native.so_path.display().to_string()));
        }
        builder.native_library(map_abi(native.abi), &native.so_path)?;
    }

    if let Some(web_dir) = &req.web_dir {
        if web_dir.is_dir() {
            add_web_assets(&mut builder, web_dir, web_dir)?;
        }
    }

    let identity = load_or_create_debug_identity(&req.key_pem)?;
    builder.sign_with(Signer::new(identity));

    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).map_err(|source| PackError::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }
    builder.write(output)?;

    // 打包后立即用纯 Rust 自检 APK 签名完整性
    let report = verify(output)?;
    let bytes = fs::metadata(output)
        .map_err(|source| PackError::Io {
            path: output.display().to_string(),
            source,
        })?
        .len();

    Ok(PackOutcome {
        apk_path: output.to_path_buf(),
        bytes,
        schemes: format!("{:?}", report.schemes),
    })
}

fn map_abi(abi: TargetAbi) -> Abi {
    match abi {
        TargetAbi::X86_64 => Abi::X86_64,
        TargetAbi::Arm64V8a => Abi::Arm64V8a,
    }
}

fn build_manifest_xml(cfg: &LapkConfig) -> String {
    let pkg = xml_escape(&cfg.app.package);
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="{pkg}">
    <application
        android:usesCleartextTraffic="true"
        android:allowBackup="false">
        <activity
            android:name="org.lilyco.shell.WebViewActivity"
            android:exported="true"
            android:configChanges="orientation|screenSize|keyboardHidden">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>
</manifest>
"#
    )
}

fn xml_escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn add_web_assets(builder: &mut ApkBuilder, root: &Path, dir: &Path) -> Result<(), PackError> {
    let entries = fs::read_dir(dir).map_err(|source| PackError::Io {
        path: dir.display().to_string(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| PackError::Io {
            path: dir.display().to_string(),
            source,
        })?;
        let path = entry.path();
        if path.is_dir() {
            add_web_assets(builder, root, &path)?;
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .map_err(|e| PackError::Cert(e.to_string()))?;
        let asset_path = format!("web/{}", rel.to_string_lossy().replace('\\', "/"));
        let bytes = fs::read(&path).map_err(|source| PackError::Io {
            path: path.display().to_string(),
            source,
        })?;
        builder.asset(&asset_path, bytes)?;
    }
    Ok(())
}

/// 读取或自动生成纯 Rust 自签名调试证书（ECDSA P-256 PEM，零 keytool / OpenSSL）。
fn load_or_create_debug_identity(key_pem: &Path) -> Result<SigningIdentity, PackError> {
    if key_pem.is_file() {
        return Ok(SigningIdentity::from_pem_file(key_pem)?);
    }
    let cert = rcgen::generate_simple_self_signed(vec!["lilyco-apk.local".to_string()])
        .map_err(|e| PackError::Cert(e.to_string()))?;
    let combined_pem = format!("{}\n{}\n", cert.key_pair.serialize_pem(), cert.cert.pem());
    if let Some(parent) = key_pem.parent() {
        fs::create_dir_all(parent).map_err(|source| PackError::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }
    fs::write(key_pem, &combined_pem).map_err(|source| PackError::Io {
        path: key_pem.display().to_string(),
        source,
    })?;
    SigningIdentity::from_pem(&combined_pem).map_err(|e| PackError::Cert(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lapk_core::{AndroidMeta, AppMeta, BuildMeta};

    #[test]
    fn packs_and_verifies_signed_apk_without_jdk() {
        let dir = std::env::temp_dir().join("lapk-packer-unit-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");

        // 构造含 1 个 16KiB 对齐 PT_LOAD 段的最小合法 64 位 ELF（测试打包器与对齐校验）
        let fake_so = dir.join("libapp.so");
        let mut elf = vec![0u8; 120];
        elf[0..4].copy_from_slice(b"\x7fELF");
        elf[4] = 2; // ELFCLASS64
        elf[5] = 1; // ELFDATA2LSB
        elf[6] = 1; // EV_CURRENT
        elf[16..18].copy_from_slice(&3u16.to_le_bytes()); // ET_DYN
        elf[18..20].copy_from_slice(&62u16.to_le_bytes()); // EM_X86_64
        elf[20..24].copy_from_slice(&1u32.to_le_bytes()); // EV_CURRENT
        elf[32..40].copy_from_slice(&64u64.to_le_bytes()); // e_phoff = 64
        elf[52..54].copy_from_slice(&64u16.to_le_bytes()); // e_ehsize = 64
        elf[54..56].copy_from_slice(&56u16.to_le_bytes()); // e_phentsize = 56
        elf[56..58].copy_from_slice(&1u16.to_le_bytes()); // e_phnum = 1
                                                          // Program header @ offset 64: PT_LOAD (1), PF_R|PF_X (5), align = 0x4000 (16KiB)
        elf[64..68].copy_from_slice(&1u32.to_le_bytes()); // p_type = PT_LOAD
        elf[68..72].copy_from_slice(&5u32.to_le_bytes()); // p_flags = PF_R | PF_X
        elf[96..104].copy_from_slice(&120u64.to_le_bytes()); // p_filesz
        elf[104..112].copy_from_slice(&120u64.to_le_bytes()); // p_memsz
        elf[112..120].copy_from_slice(&0x4000u64.to_le_bytes()); // p_align = 16KiB
        fs::write(&fake_so, &elf).expect("write so");

        let cfg = LapkConfig {
            app: AppMeta {
                package: "org.lilyco.test".into(),
                label: "Test App".into(),
                version_code: 1,
                version_name: "0.1.0".into(),
            },
            build: BuildMeta {
                crate_dir: ".".into(),
                lib_name: "app".into(),
                web_dir: "web".into(),
                output: "out.apk".into(),
            },
            android: AndroidMeta {
                min_sdk: 24,
                target_sdk: 34,
                abis: vec![TargetAbi::X86_64],
            },
        };
        let apk_out = dir.join("test.apk");
        let pem = dir.join("debug.pem");
        let outcome = pack_apk(
            &PackRequest {
                config: cfg,
                natives: vec![NativeInput {
                    abi: TargetAbi::X86_64,
                    so_path: fake_so,
                }],
                web_dir: None,
                key_pem: pem,
            },
            &apk_out,
        )
        .expect("pack_apk ok");
        assert!(outcome.apk_path.is_file());
        assert!(outcome.bytes > 4000);
        let _ = fs::remove_dir_all(&dir);
    }
}

use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// 支持的 Android 原生 ABI（纯 Rust 强类型枚举）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetAbi {
    #[serde(rename = "x86_64")]
    X86_64,
    #[serde(rename = "arm64-v8a")]
    Arm64V8a,
}

impl TargetAbi {
    pub const fn rust_target(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64-linux-android",
            Self::Arm64V8a => "aarch64-linux-android",
        }
    }

    pub const fn android_abi(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Arm64V8a => "arm64-v8a",
        }
    }

    pub const fn ndk_clang_prefix(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64-linux-android",
            Self::Arm64V8a => "aarch64-linux-android",
        }
    }
}

/// 应用标识元数据（Rule of 4: 4 fields）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppMeta {
    pub package: String,
    pub label: String,
    pub version_code: u32,
    pub version_name: String,
}

/// 构建路径配置（Rule of 4: 4 fields）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildMeta {
    pub crate_dir: String,
    pub lib_name: String,
    pub web_dir: String,
    pub output: String,
}

/// Android SDK 与 ABI 配置（Rule of 4: 3 fields）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AndroidMeta {
    pub min_sdk: u32,
    pub target_sdk: u32,
    pub abis: Vec<TargetAbi>,
}

/// 外置 `lapk.toml` 顶层强类型配置（Rule of 4: 3 fields，零硬编码）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LapkConfig {
    pub app: AppMeta,
    pub build: BuildMeta,
    pub android: AndroidMeta,
}

impl LapkConfig {
    pub fn validate(&self) -> Result<(), CoreError> {
        validate_package_name(&self.app.package)?;
        if self.app.label.trim().is_empty() {
            return Err(CoreError::InvalidInput("app.label 不能为空".into()));
        }
        if self.android.min_sdk > self.android.target_sdk {
            return Err(CoreError::InvalidSdkRange {
                min: self.android.min_sdk,
                target: self.android.target_sdk,
            });
        }
        if self.android.abis.is_empty() {
            return Err(CoreError::InvalidInput(
                "android.abis 至少需要一个目标架构".into(),
            ));
        }
        Ok(())
    }
}

fn validate_package_name(pkg: &str) -> Result<(), CoreError> {
    let mut parts = 0usize;
    for seg in pkg.split('.') {
        let mut chars = seg.chars();
        let Some(first) = chars.next() else {
            return Err(CoreError::InvalidPackage(pkg.into()));
        };
        if !first.is_ascii_lowercase() {
            return Err(CoreError::InvalidPackage(pkg.into()));
        }
        if !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
            return Err(CoreError::InvalidPackage(pkg.into()));
        }
        parts += 1;
    }
    if parts < 2 {
        return Err(CoreError::InvalidPackage(pkg.into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn validates_package_and_sdk_bounds() {
        let mut cfg = LapkConfig {
            app: AppMeta {
                package: "org.lilyco.sample".into(),
                label: "Sample".into(),
                version_code: 1,
                version_name: "0.1.0".into(),
            },
            build: BuildMeta {
                crate_dir: "examples/sample-app".into(),
                lib_name: "app".into(),
                web_dir: "web".into(),
                output: "dist/app.apk".into(),
            },
            android: AndroidMeta {
                min_sdk: 24,
                target_sdk: 34,
                abis: vec![TargetAbi::X86_64],
            },
        };
        assert!(cfg.validate().is_ok());

        cfg.app.package = "bad".into();
        assert!(matches!(cfg.validate(), Err(CoreError::InvalidPackage(_))));

        cfg.app.package = "org.lilyco.sample".into();
        cfg.android.min_sdk = 35;
        assert!(matches!(
            cfg.validate(),
            Err(CoreError::InvalidSdkRange { .. })
        ));
    }
}

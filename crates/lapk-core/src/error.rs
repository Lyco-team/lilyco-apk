use alloc::string::String;
use core::fmt;

/// 纯 `no_std` 领域错误类型（零 `.unwrap()`，结构化错误码与修复提示）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    InvalidPackage(String),
    InvalidInput(String),
    NotFound(u64),
    InvalidSdkRange { min: u32, target: u32 },
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPackage(pkg) => {
                write!(
                    f,
                    "非法 Android 包名 `{pkg}`（需至少两段小写标识符，如 org.lilyco.app）"
                )
            }
            Self::InvalidInput(msg) => write!(f, "输入校验失败: {msg}"),
            Self::NotFound(id) => write!(f, "记录 #{id} 不存在"),
            Self::InvalidSdkRange { min, target } => {
                write!(
                    f,
                    "SDK 范围无效: min_sdk({min}) 不能大于 target_sdk({target})"
                )
            }
        }
    }
}

impl core::error::Error for CoreError {}

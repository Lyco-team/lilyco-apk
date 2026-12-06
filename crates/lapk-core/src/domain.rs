use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// 运行时信息响应（Rule of 4: 4 fields）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeInfo {
    pub app: String,
    pub platform: String,
    pub arch: String,
    pub no_std_core: bool,
}

/// 强类型 Echo 请求（零信任：`deny_unknown_fields`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EchoReq {
    pub message: String,
}

/// 强类型 Echo 响应。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EchoResp {
    pub echoed: String,
    pub chars: usize,
}

/// 纯 `no_std` 笔记领域对象（Rule of 4: 3 fields）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: u64,
    pub title: String,
    pub body: String,
}

/// 创建笔记强类型请求（零信任：`deny_unknown_fields`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateNoteReq {
    pub title: String,
    pub body: String,
}

/// 纯 `no_std` 内存/可序列化笔记本状态机（可跨 Android cdylib、WASM、Linux 桌面复用）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteBook {
    next_id: u64,
    items: Vec<Note>,
}

impl NoteBook {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            items: Vec::new(),
        }
    }

    pub fn list(&self) -> &[Note] {
        &self.items
    }

    pub fn add(&mut self, req: CreateNoteReq) -> Result<Note, CoreError> {
        let title = req.title.trim();
        if title.is_empty() || title.chars().count() > 80 {
            return Err(CoreError::InvalidInput("标题需为 1–80 个非空字符".into()));
        }
        let body = req.body.trim();
        if body.chars().count() > 1000 {
            return Err(CoreError::InvalidInput("正文不能超过 1000 字符".into()));
        }
        let id = self.next_id.max(1);
        self.next_id = id.saturating_add(1);
        let note = Note {
            id,
            title: title.into(),
            body: body.into(),
        };
        self.items.push(note.clone());
        Ok(note)
    }

    pub fn remove(&mut self, id: u64) -> Result<Note, CoreError> {
        let pos = self
            .items
            .iter()
            .position(|n| n.id == id)
            .ok_or(CoreError::NotFound(id))?;
        Ok(self.items.remove(pos))
    }

    pub fn echo(req: EchoReq) -> Result<EchoResp, CoreError> {
        let trimmed = req.message.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 256 {
            return Err(CoreError::InvalidInput("消息需为 1–256 个非空字符".into()));
        }
        Ok(EchoResp {
            chars: trimmed.chars().count(),
            echoed: trimmed.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notebook_crud_and_validation() {
        let mut nb = NoteBook::new();
        assert!(nb
            .add(CreateNoteReq {
                title: "   ".into(),
                body: "x".into()
            })
            .is_err());

        let n = nb
            .add(CreateNoteReq {
                title: "Waydroid 验证".into(),
                body: "纯 Rust no_std 核心".into(),
            })
            .expect("add ok");
        assert_eq!(n.id, 1);
        assert_eq!(nb.list().len(), 1);

        let removed = nb.remove(1).expect("remove ok");
        assert_eq!(removed.title, "Waydroid 验证");
        assert_eq!(nb.remove(1), Err(CoreError::NotFound(1)));
    }
}

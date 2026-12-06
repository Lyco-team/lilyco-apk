use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use lapk_core::{CreateNoteReq, Note, NoteBook};

/// 线程安全、原子落盘的笔记本持久化容器（断电安全：写临时文件再 rename）。
pub struct NoteStore {
    path: PathBuf,
    book: Mutex<NoteBook>,
}

impl NoteStore {
    pub fn open(data_dir: &Path) -> Self {
        let path = data_dir.join("notes.json");
        let book = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<NoteBook>(&s).ok())
            .unwrap_or_default();
        Self {
            path,
            book: Mutex::new(book),
        }
    }

    pub fn list(&self) -> Vec<Note> {
        self.book
            .lock()
            .map(|g| g.list().to_vec())
            .unwrap_or_default()
    }

    pub fn add(&self, req: CreateNoteReq) -> Result<Note, String> {
        let mut guard = self
            .book
            .lock()
            .map_err(|_| "状态锁异常，请重试".to_string())?;
        let note = guard.add(req).map_err(|e| e.to_string())?;
        self.persist(&guard);
        Ok(note)
    }

    pub fn remove(&self, id: u64) -> Result<Note, String> {
        let mut guard = self
            .book
            .lock()
            .map_err(|_| "状态锁异常，请重试".to_string())?;
        let note = guard.remove(id).map_err(|e| e.to_string())?;
        self.persist(&guard);
        Ok(note)
    }

    fn persist(&self, book: &NoteBook) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_vec_pretty(book) {
            let tmp = self.path.with_extension("json.tmp");
            if fs::write(&tmp, &json).is_ok() {
                let _ = fs::rename(&tmp, &self.path);
            }
        }
    }
}

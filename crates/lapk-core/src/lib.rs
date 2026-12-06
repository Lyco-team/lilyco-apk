#![no_std]
extern crate alloc;

pub mod config;
pub mod domain;
pub mod error;

pub use config::{AndroidMeta, AppMeta, BuildMeta, LapkConfig, TargetAbi};
pub use domain::{CreateNoteReq, EchoReq, EchoResp, Note, NoteBook, RuntimeInfo};
pub use error::CoreError;

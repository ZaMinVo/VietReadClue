//! Các engine và quy trình tạo câu hỏi.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use rc_contract::{AppError, ErrorKind};

pub mod api;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub mod cli;
pub mod mask;
pub mod pipeline;
pub mod secrets;

#[derive(Clone, Default)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Hủy là sự kiện riêng trong rc-contract, không phải lỗi để hiện cho người dùng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiFailure {
    Cancelled,
    App(AppError),
}

impl From<AppError> for AiFailure {
    fn from(error: AppError) -> Self {
        Self::App(error)
    }
}

fn failure(kind: ErrorKind, retryable: bool) -> AiFailure {
    AppError { kind, retryable }.into()
}

pub struct AiRequest {
    pub instructions: String,
    pub passage: String,
    pub schema: &'static str,
    pub timeout: Duration,
}

pub trait Engine: Send + Sync {
    /// Chạy trên luồng nền. Tôn trọng timeout và thoát trong hai giây khi hủy.
    fn complete(&self, req: &AiRequest, cancel: &CancelFlag) -> Result<String, AiFailure>;

    /// Mô hình máy chủ báo đã viết câu trả lời thành công gần nhất; `None` nếu
    /// engine không cho biết.
    fn answered_by(&self) -> Option<String> {
        None
    }
}

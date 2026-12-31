//! Câu chữ tiếng Việt và bảng đổi lỗi `ErrorKind` sang thông báo dễ hiểu.

use rc_contract::{
    CLAUDE_MIN_VERSION, DraftWarning, DropReason, EngineId, EngineState, ErrorKind, Kind, Level,
    Progress, ReportReason, ReviewStatus, SetOrigin, SignInPrompt, Stage,
};

/// Nhãn đi kèm cho câu/bộ do AI viết (kể cả khi đã duyệt hoặc là bài kèm sẵn).
pub const AI_GENERATED_LABEL: &str = "AI viết";

/// Phiên bản Codex CLI đã đo cờ cách ly (khớp `rc-ai/src/cli/mod.rs`; chờ `rc-contract` xuất hằng số).
pub const CODEX_MEASURED_VERSION: &str = "0.180.0";

/// Thông báo lỗi cho người dùng: tiêu đề ngắn và việc cần làm tiếp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorText {
    pub title: String,
    pub next_step: String,
}

impl ErrorText {
    fn new(title: impl Into<String>, next_step: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            next_step: next_step.into(),
        }
    }
}

/// Không có nhánh `_`: thêm `ErrorKind` mới sẽ lỗi biên dịch tới khi có câu tiếng Việt.
pub fn error_message(kind: &ErrorKind) -> ErrorText {
    use ErrorKind as E;
    match kind {
        E::FileTooLarge { max_bytes } => {
            let max_mb = (*max_bytes as f64) / (1024.0 * 1024.0);
            ErrorText::new(
                format!("Tệp quá lớn (tối đa {max_mb:.1} MB)."),
                "Chọn tệp nhỏ hơn hoặc tách văn bản thành từng bài ngắn.",
            )
        }
        E::UnsupportedFile => ErrorText::new(
            "Định dạng tệp chưa được hỗ trợ.",
            "Chọn tệp PDF, ảnh (PNG/JPG) hoặc dán trực tiếp văn bản.",
        ),
        E::CorruptFile => ErrorText::new(
            "Không đọc được tệp vì tệp bị hỏng hoặc không đúng cấu trúc.",
            "Kiểm tra lại tệp gốc hoặc dán nội dung văn bản vào ô nhập.",
        ),
        E::PdfHasNoText => ErrorText::new(
            "Tệp PDF này không có lớp chữ để trích xuất.",
            "Xuất trang PDF thành ảnh để nhận dạng chữ hoặc dán văn bản.",
        ),
        E::PdfLocked => ErrorText::new(
            "Tệp PDF đang bị khóa bằng mật khẩu.",
            "Mở khóa tệp PDF trước rồi nhập lại vào VietReadClue.",
        ),
        E::NoTextFound => ErrorText::new(
            "Không tìm thấy chữ trong tệp vừa chọn.",
            "Thử ảnh rõ nét hơn, đủ sáng hoặc dán trực tiếp văn bản.",
        ),
        E::TextLength { words, min, max } => ErrorText::new(
            format!("Độ dài bài ({words} từ) chưa nằm trong khoảng {min}–{max} từ."),
            "Thêm hoặc cắt bớt nội dung để bài nằm đúng khoảng cho phép rồi lưu lại.",
        ),
        E::AdultRequired => ErrorText::new(
            "Tính năng này chỉ dành cho khu người lớn.",
            "Mở khu người lớn và xác nhận bạn từ 18 tuổi trở lên trước khi tiếp tục.",
        ),
        E::NotSignedIn => ErrorText::new(
            "Chưa đăng nhập công cụ AI đã chọn.",
            "Vào khu người lớn để đăng nhập hoặc nhập khóa API rồi thử lại.",
        ),
        E::CliMissing => ErrorText::new(
            "Chưa cài đặt công cụ AI trên máy này.",
            "Cài đặt công cụ tương ứng hoặc chọn cách kết nối khác trong khu người lớn.",
        ),
        E::CliTooOld { found } => {
            let [major, minor, patch] = CLAUDE_MIN_VERSION;
            ErrorText::new(
                format!("Claude Code đang cài ({found}) quá cũ."),
                format!(
                    "Cần bản {major}.{minor}.{patch} trở lên. Chạy `claude update` trong Terminal rồi mở lại khu người lớn để kiểm tra."
                ),
            )
        }
        E::CliUnmeasured { found } => ErrorText::new(
            if found.is_empty() {
                "Không đọc được phiên bản công cụ AI đang cài nên chưa dùng được.".to_owned()
            } else {
                format!("Phiên bản công cụ AI đang cài ({found}) chưa được kiểm an toàn.")
            },
            format!(
                "Với Codex, app đã kiểm bản {CODEX_MEASURED_VERSION} (cài đúng bản đó). Với công cụ khác, cài phiên bản app đã kiểm hoặc chọn cách kết nối khác trong khu người lớn."
            ),
        ),
        E::ConsentRequired => ErrorText::new(
            "Cần đồng ý điều khoản trước khi gửi bài cho AI.",
            "Xem trước nội dung sẽ gửi và xác nhận đồng ý trong khu người lớn.",
        ),
        E::Offline => ErrorText::new(
            "Không có kết nối mạng.",
            "Kiểm tra mạng rồi thử lại, hoặc tiếp tục làm bài kèm sẵn offline.",
        ),
        E::RateLimited { retry_after_s } => {
            let next = match retry_after_s {
                Some(s) => format!("Đợi khoảng {s} giây rồi gửi lại yêu cầu."),
                None => "Đợi một lúc rồi gửi lại yêu cầu.".to_owned(),
            };
            ErrorText::new("Bạn đang gửi yêu cầu hơi nhanh.", next)
        }
        E::Refused => ErrorText::new(
            "Dịch vụ AI từ chối xử lý yêu cầu này.",
            "Kiểm tra nội dung bài đọc hoặc thử chọn công cụ AI khác.",
        ),
        E::TimedOut => ErrorText::new(
            "Yêu cầu mất quá nhiều thời gian và đã dừng.",
            "Thử lại khi mạng ổn định hơn hoặc chọn bài đọc ngắn hơn.",
        ),
        E::BadModelOutput => ErrorText::new(
            "Kết quả từ AI không đúng định dạng cần thiết.",
            "Thử tạo lại câu hỏi một lần nữa.",
        ),
        E::NoUsableQuestions { dropped } => ErrorText::new(
            format!("Chưa giữ được câu hỏi nào hợp lệ (đã loại {dropped} câu)."),
            "Thử tạo lại hoặc chọn bài đọc có thông tin rõ ràng hơn.",
        ),
        E::Busy => ErrorText::new(
            "Đang có một lượt tạo câu hỏi khác đang chạy.",
            "Đợi lượt hiện tại xong hoặc bấm Hủy trước khi tạo lượt mới.",
        ),
        E::EngineCrashed => ErrorText::new(
            "Công cụ AI dừng đột ngột.",
            "Thử lại yêu cầu. Nếu vẫn lặp lại, khởi động lại app.",
        ),
        E::NotInThisBuild => ErrorText::new(
            "Tính năng này chưa có trong bản VietReadClue hiện tại.",
            "Dùng các bài kèm sẵn hoặc chọn công cụ khác đang sẵn sàng.",
        ),
        E::ModelMissing => ErrorText::new(
            "Chưa có mô hình AI trên máy.",
            "Vào khu người lớn để tải mô hình hoặc dùng bộ câu hỏi kèm sẵn.",
        ),
        E::ChecksumMismatch => ErrorText::new(
            "Tệp mô hình tải về không khớp mã kiểm tra an toàn.",
            "Xóa tệp lỗi và tải lại để đảm bảo an toàn.",
        ),
        E::DiskFull { need_bytes } => {
            let need_gb = (*need_bytes as f64) / (1024.0 * 1024.0 * 1024.0);
            ErrorText::new(
                format!("Ổ đĩa không đủ chỗ trống (cần thêm khoảng {need_gb:.1} GB)."),
                "Giải phóng bớt dung lượng trên máy rồi thử lại.",
            )
        }
        E::NotEnoughMemory => ErrorText::new(
            "Máy không đủ bộ nhớ để chạy tác vụ này.",
            "Đóng bớt các ứng dụng đang mở rồi thử lại.",
        ),
        E::SetVersionUnsupported { found } => ErrorText::new(
            format!("Phiên bản tệp bộ câu hỏi ({found}) chưa được hỗ trợ."),
            "Cập nhật VietReadClue lên bản mới hơn hoặc xin lại tệp đúng định dạng.",
        ),
        E::SetInvalid => ErrorText::new(
            "Tệp bộ câu hỏi không hợp lệ hoặc bị thiếu dữ liệu.",
            "Kiểm tra lại tệp .readclue hoặc xuất lại từ khu người lớn.",
        ),
        E::NotAllApproved { pending } => ErrorText::new(
            format!("Còn {pending} câu hỏi chưa được người lớn duyệt."),
            "Vào khu người lớn để duyệt hết các câu chờ trước khi làm hoặc xuất.",
        ),
        E::NotFound => ErrorText::new(
            "Không tìm thấy dữ liệu được yêu cầu.",
            "Tải lại danh sách bài đọc và thử lại.",
        ),
        E::PermissionDenied => ErrorText::new(
            "Không có quyền truy cập tệp hoặc thư mục này.",
            "Chọn vị trí lưu khác mà bạn có quyền ghi, ví dụ thư mục Tài liệu.",
        ),
        E::Storage => ErrorText::new(
            "Không thể lưu hoặc đọc dữ liệu trên máy.",
            "Kiểm tra dung lượng ổ đĩa và quyền truy cập rồi thử lại.",
        ),
    }
}

pub fn level_label(level: Level) -> &'static str {
    match level {
        Level::NhanBiet => "Nhận biết",
        Level::ThongHieu => "Thông hiểu",
        Level::VanDung => "Vận dụng",
    }
}

pub fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::MainIdea => "Ý chính",
        Kind::Detail => "Chi tiết",
        Kind::Inference => "Suy luận",
        Kind::Vocabulary => "Từ vựng",
    }
}

pub fn set_origin_label(origin: SetOrigin) -> &'static str {
    match origin {
        SetOrigin::Bundled => "Bài kèm sẵn",
        SetOrigin::AdultApproved => "Người lớn đã duyệt",
        SetOrigin::AiDraft => "AI tạo, chưa duyệt",
    }
}

pub fn report_reason_label(reason: ReportReason) -> &'static str {
    match reason {
        ReportReason::WrongAnswer => "Đáp án đúng chưa chính xác",
        ReportReason::TwoAnswers => "Có hai đáp án đúng",
        ReportReason::WrongEvidence => "Đoạn căn cứ không khớp",
        ReportReason::Unsuitable => "Nội dung chưa phù hợp lứa tuổi",
        ReportReason::Other => "Lý do khác",
    }
}

pub fn progress_label(progress: &Progress) -> String {
    match progress {
        Progress::Stage(stage) => match stage {
            Stage::Reading => "Đang đọc tệp…".to_owned(),
            Stage::Recognizing => "Đang nhận dạng chữ…".to_owned(),
            Stage::Generating { round } => format!("Đang tạo câu hỏi (vòng {round})…"),
            Stage::Checking { done, total } => format!("Đang kiểm tra câu hỏi ({done}/{total})…"),
            Stage::Saving => "Đang lưu…".to_owned(),
        },
        Progress::Bytes { done, total } => {
            let done_mb = (*done as f64) / (1024.0 * 1024.0);
            let total_mb = (*total as f64) / (1024.0 * 1024.0);
            format!("Đang tải ({done_mb:.1}/{total_mb:.1} MB)…")
        }
        Progress::WaitingForPerson(prompt) => match prompt {
            SignInPrompt::Terminal => {
                "Đang chờ bạn hoàn tất đăng nhập trong cửa sổ dòng lệnh…".to_owned()
            }
            SignInPrompt::DeviceCode { url, code } => {
                format!("Mở {url} và nhập mã {code} để đăng nhập.")
            }
            SignInPrompt::Browser => "Đang chờ bạn hoàn tất đăng nhập trên trình duyệt…".to_owned(),
        },
    }
}

pub fn draft_warning_label(warning: &DraftWarning) -> String {
    match warning {
        DraftWarning::OcrNeedsCheck => {
            "Văn bản nhận dạng từ ảnh/PDF: hãy đọc lại và sửa lỗi chính tả trước khi lưu."
                .to_owned()
        }
        DraftWarning::LooksGarbled => {
            "Nội dung có vẻ bị lỗi phông hoặc ký tự lạ, hãy kiểm tra lại.".to_owned()
        }
        DraftWarning::TooShort { min } => {
            format!("Bài đọc ngắn hơn mức tối thiểu ({min} từ).")
        }
        DraftWarning::TooLong { max } => {
            format!("Bài đọc dài hơn mức tối đa ({max} từ).")
        }
    }
}

pub fn engine_label(id: EngineId) -> &'static str {
    match id {
        EngineId::ClaudeCode => "Claude Code",
        EngineId::Codex => "Codex",
        EngineId::ChatGptPlan => "Gói ChatGPT",
        EngineId::ApiKeyAnthropic => "Khóa API Anthropic",
        EngineId::LocalGemma => "Gemma trên máy",
    }
}

pub fn engine_provider_name(id: EngineId) -> &'static str {
    match id {
        EngineId::ClaudeCode | EngineId::ApiKeyAnthropic => "Anthropic",
        EngineId::Codex | EngineId::ChatGptPlan => "OpenAI",
        EngineId::LocalGemma => "Mô hình trên máy",
    }
}

pub fn consent_notice(id: EngineId) -> String {
    let provider = engine_provider_name(id);
    match id {
        EngineId::ApiKeyAnthropic => format!(
            "Nội dung bài đọc (đã che số theo quy tắc cục bộ) sẽ được gửi tới {provider} qua API key. \
             Dữ liệu gửi qua API được {provider} giữ 30 ngày; nội dung bị hệ thống an toàn gắn cờ có thể được giữ tới 2 năm và điểm phân loại an toàn của nội dung bị gắn cờ có thể được giữ tới 7 năm. \
             Khi mô hình chính từ chối, câu trả lời có thể đến từ một mô hình dự phòng (Claude khác) của {provider}."
        ),
        EngineId::LocalGemma => {
            "Văn bản chỉ được xử lý trên máy này, không gửi ra ngoài mạng.".to_owned()
        }
        _ => format!(
            "Nội dung bài đọc (đã che số theo quy tắc cục bộ) sẽ được gửi tới {provider} qua công cụ bạn đã đăng nhập trên máy."
        ),
    }
}

pub fn cli_install_guide(id: EngineId) -> Option<String> {
    match id {
        EngineId::ClaudeCode => {
            let [major, minor, patch] = CLAUDE_MIN_VERSION;
            Some(format!(
                "Cài Claude Code từ trang chính thức của Anthropic (cần bản {major}.{minor}.{patch} trở lên). Sau khi cài xong, bấm \"Làm mới\" để kiểm tra."
            ))
        }
        EngineId::Codex => Some(format!(
            "Cài Codex CLI đúng bản đã kiểm {CODEX_MEASURED_VERSION} (ví dụ: `npm install -g @openai/codex@{CODEX_MEASURED_VERSION}`). Sau khi cài xong, bấm \"Làm mới\" để kiểm tra."
        )),
        _ => None,
    }
}

pub fn engine_state_label(state: EngineState) -> String {
    match state {
        EngineState::NotInstalled => "Chưa cài đặt".to_owned(),
        EngineState::SignedOut => "Chưa đăng nhập".to_owned(),
        EngineState::Ready => "Sẵn sàng".to_owned(),
        EngineState::Unknown => "Chưa rõ".to_owned(),
        EngineState::CliTooOld => "Phiên bản quá cũ".to_owned(),
        EngineState::CliUnmeasured => "Phiên bản chưa được kiểm".to_owned(),
        EngineState::NotInThisBuild => "Chưa có trong bản này".to_owned(),
        EngineState::ModelMissing { bytes } => {
            let gb = (bytes as f64) / (1024.0 * 1024.0 * 1024.0);
            format!("Chưa tải mô hình ({gb:.1} GB)")
        }
    }
}

pub fn review_status_label(status: ReviewStatus) -> &'static str {
    match status {
        ReviewStatus::Pending => "Chờ duyệt",
        ReviewStatus::Approved => "Đã duyệt",
        ReviewStatus::Rejected => "Đã bỏ",
    }
}

pub fn drop_reason_label(reason: DropReason) -> &'static str {
    match reason {
        DropReason::BadShape => "sai khuôn",
        DropReason::EvidenceNotFound => "không tìm thấy căn cứ",
        DropReason::DuplicateOptions => "trùng phương án",
        DropReason::WordOverlap => "trùng lặp câu chữ",
        DropReason::SolverDisagrees => "kiểm tra không khớp đáp án",
        DropReason::EvidenceInsufficient => "căn cứ chưa đủ",
        DropReason::DuplicateQuestion => "trùng câu hỏi",
        DropReason::Unsuitable => "chưa phù hợp lứa tuổi",
    }
}

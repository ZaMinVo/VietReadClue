//! Kiểu dữ liệu, trait và lỗi dùng chung giữa phần AI/lõi và giao diện. Không I/O.
//! Đặc tả: `openspec/changes/add-readclue-mvp/design.md` mục 2.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

pub use secrecy::SecretString;
pub use time::Date;
pub use uuid::Uuid;

/// Claude Code cũ nhất được dùng: bản đã đo cờ cách ly. Đo trên bản cũ hơn
/// rồi mới được hạ.
pub const CLAUDE_MIN_VERSION: [u32; 3] = [2, 1, 358];

pub const CONTRACT_VERSION: u32 = 1;

/// Phiên bản thông báo đồng ý gửi bài. Tăng khi nội dung thông báo đổi về nghĩa;
/// đồng ý ghi theo phiên bản khác không còn hiệu lực.
pub const CONSENT_NOTICE_VERSION: u32 = 3;

/// Tăng dần trong một lần mở app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct JobId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DocumentId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SetId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct QuestionId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OptionId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SessionId(pub Uuid);

/// Không có lời gọi chặn: gửi lệnh, nhận sự kiện.
pub trait ReadClue: Send + Sync {
    /// Trả ngay, không I/O.
    fn submit(&self, cmd: Command) -> JobId;
    /// Gọi nhiều lần hoặc job đã xong đều vô hại.
    fn cancel(&self, job: JobId);
    /// Không chặn, theo thứ tự `seq`.
    fn drain_events(&self) -> Vec<Event>;
    /// Giao diện dùng để gọi `request_repaint`. Được phép gọi `drain_events` bên trong.
    fn set_waker(&self, wake: Arc<dyn Fn() + Send + Sync>);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub job: JobId,
    pub seq: u64,
    pub body: EventBody,
}

/// Mỗi job có không hoặc nhiều `Progress`, rồi đúng một `Done`, `Failed` hoặc `Cancelled`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventBody {
    Progress(Progress),
    Done(Reply),
    Failed(AppError),
    Cancelled,
}

/// Chú thích sau mỗi lệnh là `Reply` khi thành công.
#[derive(Debug, Clone)]
pub enum Command {
    // Văn bản
    ImportText {
        title: String,
        text: String,
    }, // Draft
    ImportFile {
        path: PathBuf,
    }, // Draft
    SaveDocument {
        title: String,
        text: String,
        source: SourceKind,
    }, // Document
    ListDocuments, // Documents
    GetDocument {
        id: DocumentId,
    }, // Document
    /// Bài có `source = Bundled` chỉ xóa được trong khu người lớn; ở ngoài trả `AdultRequired`.
    /// Bài nguồn khác xóa được ở cả hai khu.
    DeleteDocument {
        id: DocumentId,
    }, // Unit, xóa cả bộ câu hỏi và bài làm
    // Khu người lớn
    EnterAdultArea {
        attested_18_plus: bool,
    }, // Unit; hết hiệu lực khi đóng app
    LeaveAdultArea, // Unit
    ListEngines,    // Engines
    SignIn {
        engine: EngineId,
    }, // Unit
    SignOut {
        engine: EngineId,
    }, // Unit
    SetApiKey {
        engine: EngineId,
        key: SecretString,
    }, // Unit, không gọi mạng
    PreviewOutbound {
        document: DocumentId,
        engine: EngineId,
    }, // Outbound, không gọi mạng
    RecordConsent {
        engine: EngineId,
        notice_version: u32,
    }, // Unit
    RevokeConsent {
        engine: EngineId,
    }, // Unit
    // Câu hỏi
    GenerateQuiz {
        document: DocumentId,
        engine: EngineId,
        level: Level,
    }, // Generated
    ListSets, // Sets
    GetSetForReview {
        id: SetId,
    }, // SetForReview (có đáp án)
    ReviewQuestion {
        id: QuestionId,
        decision: Decision,
    }, // Unit
    ExportSet {
        id: SetId,
        path: PathBuf,
    }, // Exported
    /// Không đổi trạng thái duyệt của bộ đã có. File khớp một bộ còn là `AiDraft` thì ngoài
    /// khu người lớn trả `AdultRequired`.
    ImportSet {
        path: PathBuf,
    }, // SetSummary
    // Học sinh
    StartPractice {
        set: SetId,
    }, // Session
    StartReview, // Session
    SubmitAnswer {
        session: SessionId,
        question: QuestionId,
        option: OptionId,
    }, // Answer
    ReportQuestion {
        id: QuestionId,
        reason: ReportReason,
    }, // Unit
    GetAnalytics, // Analytics
    // Mô hình trên máy và dữ liệu
    DownloadModel {
        accepted_bytes: u64,
    }, // Unit
    DeleteModel, // Unit
    ExportStudentData {
        path: PathBuf,
    }, // Exported
    DeleteStudentData, // Unit; giao diện đã hỏi lại
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Unit,
    Draft(Draft),
    Document(Document),
    Documents(Vec<DocumentSummary>),
    Engines(Vec<EngineStatus>),
    Outbound(OutboundPreview),
    Generated(Generated),
    Sets(Vec<SetSummary>),
    SetSummary(SetSummary),
    SetForReview(ReviewSet),
    Exported { path: PathBuf, bytes: u64 },
    Session(SessionView),
    Answer(AnswerResult),
    Analytics(Analytics),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Level {
    NhanBiet,
    ThongHieu,
    VanDung,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    MainIdea,
    Detail,
    Inference,
    Vocabulary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EngineId {
    ClaudeCode,
    Codex,
    ChatGptPlan,
    ApiKeyAnthropic,
    LocalGemma,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceKind {
    Paste,
    Pdf,
    Image,
    Bundled,
    SetFile,
}

/// `AiDraft` hiện nhãn "AI tạo, chưa duyệt".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetOrigin {
    Bundled,
    AdultApproved,
    AiDraft,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub text: String,
    pub words: u32,
    pub source: SourceKind,
    pub warnings: Vec<DraftWarning>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DraftWarning {
    OcrNeedsCheck,
    LooksGarbled,
    TooShort { min: u32 },
    TooLong { max: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub id: DocumentId,
    pub title: String,
    pub text: String,
    pub source: SourceKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSummary {
    pub id: DocumentId,
    pub title: String,
    pub words: u32,
    pub sets: u32,
    pub source: SourceKind,
}

/// Vị trí byte UTF-8 `[start, end)` trong `Document::text` (đã NFC), luôn ở ranh giới ký tự.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionView {
    pub id: OptionId,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    pub set: SetId,
    pub kept: u32,
    pub dropped: Vec<(DropReason, u32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DropReason {
    BadShape,
    EvidenceNotFound,
    DuplicateOptions,
    WordOverlap,
    SolverDisagrees,
    EvidenceInsufficient,
    DuplicateQuestion,
    Unsuitable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetSummary {
    pub id: SetId,
    pub document: DocumentId,
    pub title: String,
    pub origin: SetOrigin,
    pub questions: u32,
    pub approved: u32,
    /// Câu do AI viết, kể cả khi người lớn đã duyệt hoặc là bài kèm sẵn.
    pub ai_generated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewSet {
    pub summary: SetSummary,
    pub questions: Vec<ReviewItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewItem {
    pub id: QuestionId,
    pub content: QuestionContent,
    pub status: ReviewStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionContent {
    pub stem: String,
    /// Đúng 4 phương án.
    pub options: Vec<OptionView>,
    pub correct: OptionId,
    pub explanation: String,
    /// Từ 1 đến 3 đoạn.
    pub evidence: Vec<Span>,
    pub level: Level,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReviewStatus {
    Pending,
    Approved,
    Rejected,
}

/// `Edit` đưa câu về `Pending`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Approve,
    Reject,
    Edit(QuestionContent),
}

/// Không chứa đáp án: giao diện chỉ biết đáp án sau `SubmitAnswer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionView {
    pub id: SessionId,
    pub kind: SessionKind,
    pub questions: Vec<QuestionView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionKind {
    Practice,
    Review,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionView {
    pub id: QuestionId,
    pub document: DocumentId,
    pub stem: String,
    pub options: Vec<OptionView>,
    pub level: Level,
    pub origin: SetOrigin,
    /// Như `SetSummary::ai_generated`; lượt ôn trộn nhiều bộ nên ghi theo từng câu.
    pub ai_generated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerResult {
    pub correct: bool,
    pub correct_option: OptionId,
    pub explanation: String,
    pub evidence: Vec<Span>,
    pub level_after: Level,
    pub next_review: Option<Date>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReportReason {
    WrongAnswer,
    TwoAnswers,
    WrongEvidence,
    Unsuitable,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analytics {
    pub answered: u32,
    pub by_level: Vec<(Level, Rate)>,
    pub by_kind: Vec<(Kind, Rate)>,
    pub due_reviews: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rate {
    NotEnough { answered: u32 },
    Percent { correct: u32, answered: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineStatus {
    pub id: EngineId,
    pub state: EngineState,
    pub consented: bool,
    /// CLI tìm thấy trên máy; `None` với engine không dùng CLI, chưa cài hoặc bị tắt.
    pub cli: Option<CliInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliInfo {
    pub path: PathBuf,
    /// Số phiên bản CLI tự báo; `None` nếu không đọc được.
    pub version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EngineState {
    NotInstalled,
    SignedOut,
    Ready,
    Unknown,
    NotInThisBuild,
    ModelMissing {
        bytes: u64,
    },
    /// CLI cũ hơn phiên bản tối thiểu; số đang cài nằm ở `CliInfo`.
    CliTooOld,
    /// CLI khác phiên bản đã đo cách ly (cũ hơn hoặc mới hơn) nên không được dùng.
    CliUnmeasured,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboundPreview {
    pub provider: String,
    pub text: String,
    pub masked: u32,
}

/// `Stage` không có phần trăm giả cho việc không đo được.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    Stage(Stage),
    Bytes { done: u64, total: u64 },
    WaitingForPerson(SignInPrompt),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stage {
    Reading,
    Recognizing,
    Generating { round: u8 },
    Checking { done: u8, total: u8 },
    Saving,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInPrompt {
    Terminal,
    DeviceCode { url: String, code: String },
    Browser,
}

/// Không mang nội dung bài đọc, khóa hay lời của CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppError {
    pub kind: ErrorKind,
    pub retryable: bool,
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.kind, f)
    }
}

impl std::error::Error for AppError {}

/// Không `non_exhaustive`: giao diện `match` không có nhánh `_`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorKind {
    FileTooLarge { max_bytes: u64 },
    UnsupportedFile,
    CorruptFile,
    PdfHasNoText,
    PdfLocked,
    NoTextFound,
    TextLength { words: u32, min: u32, max: u32 },
    AdultRequired,
    NotSignedIn,
    CliMissing,
    CliTooOld { found: String },
    CliUnmeasured { found: String },
    ConsentRequired,
    Offline,
    RateLimited { retry_after_s: Option<u32> },
    Refused,
    TimedOut,
    BadModelOutput,
    NoUsableQuestions { dropped: u32 },
    Busy,
    EngineCrashed,
    NotInThisBuild,
    ModelMissing,
    ChecksumMismatch,
    DiskFull { need_bytes: u64 },
    NotEnoughMemory,
    SetVersionUnsupported { found: u32 },
    SetInvalid,
    NotAllApproved { pending: u32 },
    NotFound,
    PermissionDenied,
    Storage,
}

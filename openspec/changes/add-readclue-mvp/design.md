## Context

Repo trống. Mã sẽ do Lin (lõi, AI) và Pixel (giao diện) viết song song, nên hợp đồng dưới đây phải được khóa trước. Các con số thời gian, ngưỡng là đề xuất, chưa đo. Kế hoạch chung: `docs/plans/2026-12-29-readclue-mvp.md`. Quyết định chờ chốt: `docs/decisions/`.

## Goals / Non-Goals

**Goals:** giao diện không bao giờ bị chặn bởi AI; mọi việc dài đều hủy được; test chạy không cần mô hình, mạng hay đăng nhập; học sinh không cần tài khoản.

**Non-Goals:** đồng bộ, nhiều hồ sơ học sinh trên một máy, plugin, Windows. Không chống được người cố tình sửa file hoặc dữ liệu trên máy của chính họ.

## Decisions

### 1. Chia crate, mỗi crate một chủ

| Crate | Chủ | Việc |
|---|---|---|
| `crates/rc-contract` | Lin, đổi phải có Pixel đồng ý | Kiểu dữ liệu, trait, lỗi. Không I/O |
| `crates/rc-core` | Lin | Bộ lọc, đổi mức, lịch ôn, thống kê, định dạng file. Hàm thuần |
| `crates/rc-import` | Lin | NFC, PDF, OCR. Nơi duy nhất được dùng `unsafe` (gọi thư viện của macOS) |
| `crates/rc-ai` | Lin | Các engine, quy trình tạo câu |
| `crates/rc-service` | Lin | SQLite, hàng đợi việc, cài đặt trait thật |
| `crates/rc-fake` | Lin viết bản đầu, sau đó Pixel giữ | Cài đặt trait giả, kịch bản cố định |
| `crates/rc-app` | Pixel | egui. Chỉ phụ thuộc `rc-contract`, và `rc-fake` khi bật feature `fake` |
| `crates/rc-main` | Kestrel | Ghép `rc-app` với `rc-service`, tạo file chạy |
| `crates/rc-accept` | Rigel | Test nghiệm thu, dữ liệu mẫu |

`Cargo.toml` gốc, `Cargo.lock`, `deny.toml`, `packaging/`, `.github/` do Kestrel giữ. Lin và Pixel cần thư viện mới thì nhờ Kestrel thêm, sau khi được duyệt.

`Gemma` chạy trong tiến trình hay tiến trình con: chốt sau bước thử (ADR-0002). Giao diện không bị ảnh hưởng vì chỉ thấy hợp đồng.

### 2. Hợp đồng AI ↔ giao diện (`rc-contract`, phiên bản 1)

Mọi việc đi cùng một đường: gửi lệnh, nhận sự kiện. Không có lời gọi chặn.

```rust
pub const CONTRACT_VERSION: u32 = 1;

pub struct JobId(pub u64);              // tăng dần trong một lần mở app
pub struct DocumentId(pub Uuid);        // SetId, QuestionId, OptionId, SessionId: cùng dạng

pub trait ReadClue: Send + Sync {
    fn submit(&self, cmd: Command) -> JobId;   // trả ngay, không I/O
    fn cancel(&self, job: JobId);              // gọi nhiều lần hoặc job đã xong đều vô hại
    fn drain_events(&self) -> Vec<Event>;      // không chặn, theo thứ tự seq
    fn set_waker(&self, wake: Arc<dyn Fn() + Send + Sync>); // Pixel gọi request_repaint
}

pub struct Event { pub job: JobId, pub seq: u64, pub body: EventBody }
pub enum EventBody { Progress(Progress), Done(Reply), Failed(AppError), Cancelled }
```

Luật của sự kiện:

1. Mỗi job có không hoặc nhiều `Progress`, rồi **đúng một** sự kiện kết thúc (`Done`, `Failed`, `Cancelled`). Sau đó im lặng.
2. Sau `cancel`, job kết thúc trong 2 giây. Nếu kết quả đã ghi xong trước khi hủy tới thì trả `Done`.
3. Job bị hủy hoặc lỗi không để lại dữ liệu dở dang.
4. Mỗi lúc chỉ một job AI chạy; job AI thứ hai nhận `Failed(Busy)`. Việc khác không bị chặn. Job AI là `GenerateQuiz`.
5. `seq` tăng dần chung cho mọi job trong một lần mở app.
6. Waker được gọi sau khi sự kiện đã vào hàng, và được phép gọi lại `drain_events`.

```rust
pub enum Command {
    // Văn bản
    ImportText { title: String, text: String },              // -> Draft
    ImportFile { path: PathBuf },                            // -> Draft
    SaveDocument { title: String, text: String, source: SourceKind }, // -> Document
    ListDocuments,                                           // -> Documents
    GetDocument { id: DocumentId },                          // -> Document
    DeleteDocument { id: DocumentId },                       // -> Unit, xóa cả bộ câu hỏi và bài làm
    // Khu người lớn
    EnterAdultArea { attested_18_plus: bool },               // -> Unit; hết hiệu lực khi đóng app
    LeaveAdultArea,                                          // -> Unit
    ListEngines,                                             // -> Engines
    SignIn { engine: EngineId },                             // -> Unit
    SignOut { engine: EngineId },                            // -> Unit
    SetApiKey { engine: EngineId, key: SecretString },       // -> Unit, không gọi mạng
    PreviewOutbound { document: DocumentId, engine: EngineId }, // -> Outbound, không gọi mạng
    RecordConsent { engine: EngineId, notice_version: u32 }, // -> Unit
    RevokeConsent { engine: EngineId },                      // -> Unit
    // Câu hỏi
    GenerateQuiz { document: DocumentId, engine: EngineId, level: Level }, // -> Generated
    ListSets,                                                // -> Sets
    GetSetForReview { id: SetId },                           // -> SetForReview (có đáp án)
    ReviewQuestion { id: QuestionId, decision: Decision },   // -> Unit
    ExportSet { id: SetId, path: PathBuf },                  // -> Exported
    ImportSet { path: PathBuf },                             // -> SetSummary
    // Học sinh
    StartPractice { set: SetId },                            // -> Session
    StartReview,                                             // -> Session
    SubmitAnswer { session: SessionId, question: QuestionId, option: OptionId }, // -> Answer
    ReportQuestion { id: QuestionId, reason: ReportReason }, // -> Unit
    GetAnalytics,                                            // -> Analytics
    // Mô hình trên máy và dữ liệu
    DownloadModel { accepted_bytes: u64 },                   // -> Unit
    DeleteModel,                                             // -> Unit
    ExportStudentData { path: PathBuf },                     // -> Exported
    DeleteStudentData,                                       // -> Unit; giao diện đã hỏi lại
}

pub enum Reply {
    Unit, Draft(Draft), Document(Document), Documents(Vec<DocumentSummary>),
    Engines(Vec<EngineStatus>), Outbound(OutboundPreview), Generated(Generated),
    Sets(Vec<SetSummary>), SetSummary(SetSummary), SetForReview(ReviewSet),
    Exported { path: PathBuf, bytes: u64 }, Session(SessionView), Answer(AnswerResult),
    Analytics(Analytics),
}
```

Kiểu dữ liệu:

```rust
pub enum Level { NhanBiet, ThongHieu, VanDung }
pub enum Kind { MainIdea, Detail, Inference, Vocabulary }
pub enum EngineId { ClaudeCode, Codex, ChatGptPlan, ApiKeyAnthropic, LocalGemma }
pub enum SourceKind { Paste, Pdf, Image, Bundled, SetFile }
pub enum SetOrigin { Bundled, AdultApproved, AiDraft }   // AiDraft: "AI tạo, chưa duyệt"

pub struct Draft { pub title: String, pub text: String, pub words: u32,
                   pub source: SourceKind, pub warnings: Vec<DraftWarning> }
pub enum DraftWarning { OcrNeedsCheck, LooksGarbled, TooShort { min: u32 }, TooLong { max: u32 } }
pub struct Document { pub id: DocumentId, pub title: String, pub text: String, pub source: SourceKind }
pub struct DocumentSummary { pub id: DocumentId, pub title: String, pub words: u32, pub sets: u32 }

/// Vị trí byte UTF-8 [start, end) trong Document.text (đã NFC), luôn ở ranh giới ký tự.
pub struct Span { pub start: u32, pub end: u32 }
pub struct OptionView { pub id: OptionId, pub text: String }

pub struct Generated { pub set: SetId, pub kept: u32, pub dropped: Vec<(DropReason, u32)> }
pub enum DropReason { BadShape, EvidenceNotFound, DuplicateOptions, WordOverlap,
                      SolverDisagrees, EvidenceInsufficient, DuplicateQuestion, Unsuitable }

pub struct SetSummary { pub id: SetId, pub document: DocumentId, pub title: String,
                        pub origin: SetOrigin, pub questions: u32, pub approved: u32 }
pub struct ReviewSet { pub summary: SetSummary, pub questions: Vec<ReviewItem> }
pub struct ReviewItem { pub id: QuestionId, pub content: QuestionContent, pub status: ReviewStatus }
pub struct QuestionContent { pub stem: String, pub options: Vec<OptionView>, // đúng 4
    pub correct: OptionId, pub explanation: String, pub evidence: Vec<Span>, // 1 đến 3
    pub level: Level, pub kind: Kind }
pub enum ReviewStatus { Pending, Approved, Rejected }
pub enum Decision { Approve, Reject, Edit(QuestionContent) } // Edit đưa câu về Pending

/// Không chứa đáp án: giao diện chỉ biết đáp án sau SubmitAnswer.
pub struct SessionView { pub id: SessionId, pub kind: SessionKind, pub questions: Vec<QuestionView> }
pub enum SessionKind { Practice, Review }
pub struct QuestionView { pub id: QuestionId, pub document: DocumentId, pub stem: String,
    pub options: Vec<OptionView>, pub level: Level, pub origin: SetOrigin }
pub struct AnswerResult { pub correct: bool, pub correct_option: OptionId, pub explanation: String,
    pub evidence: Vec<Span>, pub level_after: Level, pub next_review: Option<Date> }
pub enum ReportReason { WrongAnswer, TwoAnswers, WrongEvidence, Unsuitable, Other }

pub struct Analytics { pub answered: u32, pub by_level: Vec<(Level, Rate)>,
                       pub by_kind: Vec<(Kind, Rate)>, pub due_reviews: u32 }
pub enum Rate { NotEnough { answered: u32 }, Percent { correct: u32, answered: u32 } }

pub struct EngineStatus { pub id: EngineId, pub state: EngineState, pub consented: bool }
pub enum EngineState { NotInstalled, SignedOut, Ready, Unknown, NotInThisBuild,
                       ModelMissing { bytes: u64 } }
pub struct OutboundPreview { pub provider: String, pub text: String, pub masked: u32 }

pub enum Progress {
    Stage(Stage),                          // không có phần trăm giả cho việc không đo được
    Bytes { done: u64, total: u64 },       // tải mô hình
    WaitingForPerson(SignInPrompt),
}
pub enum Stage { Reading, Recognizing, Generating { round: u8 }, Checking { done: u8, total: u8 }, Saving }
pub enum SignInPrompt { Terminal, DeviceCode { url: String, code: String }, Browser }

pub struct AppError { pub kind: ErrorKind, pub retryable: bool }
pub enum ErrorKind {
    // nhập
    FileTooLarge { max_bytes: u64 }, UnsupportedFile, CorruptFile, PdfHasNoText, PdfLocked,
    NoTextFound, TextLength { words: u32, min: u32, max: u32 },
    // AI
    AdultRequired, NotSignedIn, CliMissing, CliTooOld { found: String }, ConsentRequired,
    Offline, RateLimited { retry_after_s: Option<u32> }, Refused, TimedOut, BadModelOutput,
    NoUsableQuestions { dropped: u32 }, Busy, EngineCrashed, NotInThisBuild,
    // mô hình
    ModelMissing, ChecksumMismatch, DiskFull { need_bytes: u64 }, NotEnoughMemory,
    // file bộ câu hỏi và lưu trữ
    SetVersionUnsupported { found: u32 }, SetInvalid, NotAllApproved { pending: u32 },
    NotFound, PermissionDenied, Storage,
}
```

Lỗi không mang nội dung bài đọc, khóa hay lời của CLI. Pixel giữ bảng đổi `ErrorKind` sang câu tiếng Việt; `match` không có nhánh `_` nên thêm lỗi mới sẽ lỗi biên dịch cho tới khi có câu chữ.

`SecretString` không in ra được bằng `Debug` và bị xóa khỏi bộ nhớ khi hủy (`secrecy`).

### 3. Bên trong `rc-ai`

```rust
pub trait Engine: Send + Sync {
    /// Chặn, chạy trên luồng nền. Phải thoát trong 2 giây khi cancel bật.
    fn complete(&self, req: &AiRequest, cancel: &CancelFlag) -> Result<String, AppError>;
}
pub struct AiRequest { pub instructions: String, pub passage: String,
                       pub schema: &'static str, pub timeout: Duration }
```

`passage` luôn là trường riêng và được bọc như dữ liệu. Test dùng `ScriptedEngine` trả chuỗi cố định.

Đầu ra mô hình phải theo đúng JSON này, thừa hay thiếu trường đều bị loại:

```json
{"questions":[{"stem":"…","options":["…","…","…","…"],"correct_index":0,
 "level":"nhan_biet|thong_hieu|van_dung","kind":"main_idea|detail|inference|vocabulary",
 "explanation":"…","evidence":[{"paragraph":0,"quote":"…"}]}]}
```

Mô hình chỉ trả trích dẫn và số đoạn. App tự tìm vị trí trong đoạn đó; không thấy, hoặc thấy nhiều hơn một lần, thì loại.

Một lượt tạo:

1. Che số trong văn bản: số điện thoại và số căn cước đổi mỗi chữ số thành `X`, cùng số byte, nên `Span` vẫn khớp bản gốc.
2. Gọi 1: xin 5 câu ở mức đang chọn. Kiểm các luật chắc chắn (khuôn, căn cứ, phương án, lặp từ, trùng câu).
3. Gọi 2: làm lại các câu còn lại khi có cả bài, không biết đáp án. Gọi 3: làm lại khi chỉ có căn cứ. Lệch thì loại. Gọi 2 cũng gắn cờ nội dung không hợp tuổi.
4. Còn dưới 5 câu thì xin thêm một vòng, tối đa 2 vòng, tức tối đa 6 lời gọi. Hết vòng: có câu thì trả số câu còn lại, không có thì `NoUsableQuestions`.
5. Thời hạn cả lượt: 180 giây (đề xuất, sửa sau khi đo).

Luật lặp từ: bỏ từ dừng, viết thường, NFC; loại khi phương án đúng có từ chung với câu hỏi mà cả ba phương án sai đều không có. Trùng ý trong MVP chỉ là so độ giống chữ, không hiểu nghĩa; ngưỡng chọn từ dữ liệu bước thử. Danh sách từ dừng và từ cấm là file dữ liệu do nhóm tự viết.

Cách gọi CLI. Cờ dưới đây là bộ đã đo ở bước 1.2 trên Claude Code 2.1.358 và codex-cli 0.180.0 (`docs/spikes/harness.md`):

- Claude: `claude -p --tools "" --strict-mcp-config --setting-sources "" --no-session-persistence --disable-slash-commands --output-format stream-json --verbose --json-schema <schema> --system-prompt <chỉ dẫn>`. Không dùng `--bare` vì chế độ này không đọc phiên đăng nhập thường. Lúc đo có thêm `--model sonnet --effort low`.
- Codex: `codex exec --sandbox read-only --ephemeral --ignore-user-config --ignore-rules --skip-git-repo-check --web-search disabled --no-subagents -c project_doc_max_bytes=0 --output-schema <file> --json -C <thư mục rỗng> --disable <mỗi tính năng dưới đây một lần> -`. Lúc đo có thêm `-m gpt-6.2-sol --effort low`.
- Tính năng Codex phải tắt: `shell_tool unified_exec apps plugins remote_plugin browser_use browser_use_external browser_use_full_cdp_access browser_annotation_api computer_use in_app_browser image_generation multi_agent hooks goals view_image sleep_tool tool_suggest code_mode_host workspace_dependencies shell_snapshot skill_mcp_dependency_install daemon_auto_start`.
- **Rủi ro còn lại (Codex):** mô hình vẫn được cấp công cụ `exec` và đã thử gọi khi bị ra lệnh thẳng. Lệnh chỉ bị từ chối vì `code_mode_host` đã tắt. Đây là hành vi của 0.180.0, không phải cam kết. **Mỗi khi Codex đổi phiên bản phải đo lại** (canary, ra lệnh thẳng, hủy); bản chưa đo thì không bật.
- Văn bản đi qua stdin, không qua tham số. Môi trường con chỉ có các biến cần thiết. Chạy trong nhóm tiến trình riêng để hủy được cả tiến trình cháu.
- Trạng thái: `claude auth status --json` (chỉ `loggedIn: false` mới là đã đăng xuất), `codex login status`. Quá 8 giây hoặc không đọc được thì `Unknown`, không đoán. Chỉ kiểm khi người dùng mở khu người lớn.

### 4. Dữ liệu trên máy (SQLite, `rc-service`)

```sql
PRAGMA foreign_keys = ON;  PRAGMA user_version = 1;
CREATE TABLE document (id TEXT PRIMARY KEY, title TEXT NOT NULL, body TEXT NOT NULL,
  body_sha256 TEXT NOT NULL, source TEXT NOT NULL, created_at INTEGER NOT NULL) STRICT;
CREATE TABLE question_set (id TEXT PRIMARY KEY,
  document_id TEXT NOT NULL REFERENCES document(id) ON DELETE CASCADE,
  origin TEXT NOT NULL CHECK (origin IN ('bundled','adult_approved','ai_draft')),
  engine TEXT, model TEXT, created_at INTEGER NOT NULL) STRICT;
CREATE TABLE question (id TEXT PRIMARY KEY,
  set_id TEXT NOT NULL REFERENCES question_set(id) ON DELETE CASCADE,
  position INTEGER NOT NULL, stem TEXT NOT NULL, options_json TEXT NOT NULL,
  correct_option TEXT NOT NULL, explanation TEXT NOT NULL, evidence_json TEXT NOT NULL,
  level TEXT NOT NULL CHECK (level IN ('nhan_biet','thong_hieu','van_dung')),
  kind TEXT NOT NULL CHECK (kind IN ('main_idea','detail','inference','vocabulary')),
  review TEXT NOT NULL CHECK (review IN ('pending','approved','rejected')),
  UNIQUE (set_id, position)) STRICT;
CREATE TABLE session (id TEXT PRIMARY KEY, kind TEXT NOT NULL CHECK (kind IN ('practice','review')),
  started_at INTEGER NOT NULL) STRICT;
CREATE TABLE session_question (session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
  question_id TEXT NOT NULL REFERENCES question(id) ON DELETE CASCADE, position INTEGER NOT NULL,
  PRIMARY KEY (session_id, question_id)) STRICT;
CREATE TABLE attempt (id INTEGER PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
  question_id TEXT NOT NULL REFERENCES question(id) ON DELETE CASCADE,
  chosen_option TEXT NOT NULL, correct INTEGER NOT NULL, first_try INTEGER NOT NULL,
  answered_at INTEGER NOT NULL, UNIQUE (session_id, question_id)) STRICT;
CREATE TABLE review_item (question_id TEXT PRIMARY KEY REFERENCES question(id) ON DELETE CASCADE,
  step INTEGER NOT NULL CHECK (step BETWEEN 1 AND 3), due_on TEXT NOT NULL) STRICT;
CREATE TABLE report (id INTEGER PRIMARY KEY, question_id TEXT NOT NULL
  REFERENCES question(id) ON DELETE CASCADE, reason TEXT NOT NULL, created_at INTEGER NOT NULL) STRICT;
CREATE TABLE consent (engine TEXT PRIMARY KEY, notice_version INTEGER NOT NULL,
  granted_at INTEGER NOT NULL) STRICT;
```

Mức hiện tại được tính lại từ `attempt`, không lưu riêng, nên cùng lịch sử luôn cho cùng kết quả. Khóa API nằm trong Keychain, không có trong SQLite. `*_at` là giây Unix, `due_on` là ngày theo giờ máy.

`AiDraft` thành `AdultApproved` khi mọi câu còn giữ đã được duyệt trong khu người lớn, hoặc khi nhập từ file hợp lệ. Bộ nháp do engine đám mây tạo chỉ hiện trong khu người lớn; `StartPractice` với bộ đó trả `NotAllApproved`. Bộ nháp do Gemma tạo thì học sinh làm được, kèm nhãn.

Quy tắc còn thiếu trong proposal, đề xuất ở đây:

- **Đổi mức:** bắt đầu ở Nhận biết. Lấy 5 câu trả lời lần đầu gần nhất ở mức hiện tại, tính từ lần đổi mức trước. Chưa đủ 5 thì giữ. Đúng 4–5 thì tăng, 3 thì giữ, 0–2 thì giảm. Câu ôn lại không tính.
- **Chọn câu:** một lượt 5 câu, ưu tiên mức hiện tại, thiếu thì lấy mức gần nhất, rồi theo thứ tự trong bộ.
- **Ôn sai:** sai hôm nay thì hẹn sau 1 ngày; đúng thì hẹn sau 3 ngày, rồi 7 ngày, tính từ ngày trả lời; đúng lần ba thì rời danh sách. Sai ở bất kỳ bước nào thì về bước 1. Quá hạn thì vẫn chờ, không mất bước.

### 5. File `.readclue` (JSON UTF-8, tối đa 10 MB)

```json
{"format":"readclue-set","version":1,"set_id":"uuid","title":"…",
 "document":{"title":"…","text":"… (NFC)","sha256":"…"},
 "provenance":{"ai_generated":true,"engine":"claude_code","model":"…",
               "human_review":"all_approved","reviewed_on":"2026-12-29"},
 "questions":[{"id":"uuid","stem":"…","options":[{"id":"uuid","text":"…"}],"correct":"uuid",
   "explanation":"…","evidence":[{"start":0,"end":12,"quote":"…"}],
   "level":"nhan_biet","kind":"detail"}]}
```

Khi nhập: kiểm kích thước, phiên bản, mọi luật chắc chắn, và `quote` khớp `text[start..end]`. Nhập lại cùng `set_id` cùng nội dung thì không tạo bản thứ hai; khác nội dung thì tạo bộ mới. `sha256` chỉ phát hiện file hỏng. File không ký và có chứa đáp án: học sinh rành máy đọc được, và app không chứng minh được người duyệt là ai. Chấp nhận trong MVP.

### 6. Thư viện và giấy phép (duyệt ở cổng 1)

Phiên bản và giấy phép xem trên crates.io ngày 29/12/2026. Chưa chạy `cargo deny` trên cây phụ thuộc đầy đủ.

| Thư viện | Bản | Giấy phép | Dùng ở |
|---|---|---|---|
| eframe, egui; egui_kittest (chỉ test) | 0.38.1 | MIT/Apache-2.0 | rc-app; cần Rust 1.95 |
| rfd (hộp chọn file) | 0.18.0 | MIT | rc-app |
| serde, serde_json | 1.0.230, 1.0.157 | MIT/Apache-2.0 | contract, core, ai |
| uuid, time, thiserror | 1.30.0, 0.3.55, 2.0.27 | MIT/Apache-2.0 | chung |
| secrecy, keyring | 0.10.3, 4.2.0 | MIT/Apache-2.0 | khóa API |
| rusqlite (SQLite đóng kèm) | 0.44.0 | MIT | rc-service |
| unicode-normalization, regex | 0.1.26, 1.13.2 | MIT/Apache-2.0, Unicode-3.0 | core, import |
| objc2-vision, objc2-pdf-kit | 0.3.2 | Zlib/Apache-2.0/MIT | rc-import |
| ureq | 3.6.1 | MIT/Apache-2.0 | API key, tải mô hình |
| rustix (hủy nhóm tiến trình) | 1.1.7 | Apache-2.0/MIT | rc-ai |
| sha2, tempfile | 0.11.3, 3.27.0 | MIT/Apache-2.0 | service, ai |
| Phông Be Vietnam Pro | chưa chọn bản | OFL (chưa xác minh) | rc-app |

Công cụ: Rust, cargo-deny 0.22.3, cargo-audit 0.23.0, OpenSpec CLI 2.4.2. Chỉ thêm nếu bước thử chọn: LiteRT-LM qua C API (có bản đóng sẵn cho Mac ở v0.21.0) hoặc `llama-cpp-2` 0.1.161 (cần cmake). Crate `litert-lm` trên crates.io là của bên thứ ba và cập nhật lần cuối tháng 11/2025, không đề xuất dùng.

## Risks / Trade-offs

- [Cờ cách ly CLI đổi theo phiên bản] → đặt phiên bản tối thiểu, có test hợp đồng với CLI giả, đo lại với CLI thật trước mỗi bản phát hành.
- [Bộ lọc cần tới 6 lời gọi] → đo thời gian gồm cả lọc; Gemma quá chậm thì không phát hành Gemma, không bỏ lọc.
- [Luật "chỉ đọc căn cứ" loại oan câu ý chính] → cho tối đa 3 đoạn căn cứ, ghi tỉ lệ loại theo từng loại câu ở bước thử.
- [Hợp đồng đổi giữa chừng] → sửa `rc-contract` trong một PR riêng, tăng phiên bản, Lin và Pixel cùng đồng ý.

## Migration Plan

Bản đầu, không có dữ liệu cũ. Từ bản hai: sao lưu file SQLite trước khi nâng `user_version`; bản cũ gặp phiên bản mới hơn thì báo lỗi, không ghi đè.

## Open Questions

- Các điểm trong `docs/decisions/` và phần "ZaMin cần chốt" của kế hoạch.
- Nội dung 49 yêu cầu P0.

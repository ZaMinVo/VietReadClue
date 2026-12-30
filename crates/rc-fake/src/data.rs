//! Dữ liệu cố định của bản giả. Bài đọc và câu hỏi do nhóm tự viết.

use rc_contract::*;

pub(crate) const MIN_WORDS: u32 = 150;
pub(crate) const MAX_WORDS: u32 = 1500;

pub(crate) const TITLE: &str = "Vườn rau trên sân trường";
pub(crate) const IMPORTED_TITLE: &str = "Bộ câu hỏi nhận từ file";

pub(crate) const TEXT: &str = "Đầu năm học, lớp của Na được giao một khoảng sân nhỏ phía sau thư viện. \
Ở đó trước kia chỉ có gạch vỡ và vài chiếc chậu cũ. Cô chủ nhiệm đề nghị cả lớp biến góc sân thành một \
vườn rau. Lúc đầu nhiều bạn ngần ngại vì chưa ai từng trồng cây, nhưng Na xung phong ghi chép công việc \
của từng tổ.\n\n\
Tuần đầu tiên, các bạn nhặt gạch và trộn đất với lá khô đã ủ. Tổ của Khoa gieo cải ngọt, còn tổ của Vy \
trồng rau thơm trong những chiếc chậu cũ. Mỗi sáng, hai bạn trực nhật đến sớm để tưới nước trước khi \
nắng lên. Na dán lịch trực ngay cửa lớp để không ai quên.\n\n\
Một đợt nắng gắt kéo đến vào tháng mười. Nhiều cây non rũ lá, Khoa buồn bã định nhổ bỏ. Vy gợi ý che \
luống rau bằng tấm lưới mượn của bác bảo vệ. Ba ngày sau, lá cải xanh trở lại. Cuối học kỳ, cả lớp nấu \
một nồi canh từ chính số rau mình trồng.";

pub(crate) fn words(text: &str) -> u32 {
    text.split_whitespace().count() as u32
}

pub(crate) fn draft(title: String, text: String, source: SourceKind) -> Draft {
    let words = words(&text);
    let mut warnings = Vec::new();
    if words < MIN_WORDS {
        warnings.push(DraftWarning::TooShort { min: MIN_WORDS });
    }
    if words > MAX_WORDS {
        warnings.push(DraftWarning::TooLong { max: MAX_WORDS });
    }
    Draft {
        title,
        text,
        words,
        source,
        warnings,
    }
}

pub(crate) fn engines() -> Vec<(EngineId, EngineState)> {
    vec![
        (EngineId::ClaudeCode, EngineState::Ready),
        (EngineId::Codex, EngineState::SignedOut),
        (EngineId::ChatGptPlan, EngineState::NotInThisBuild),
        (EngineId::ApiKeyAnthropic, EngineState::SignedOut),
        (EngineId::LocalGemma, EngineState::NotInThisBuild),
    ]
}

/// CLI giả chỉ để giao diện có đường dẫn và phiên bản mà hiện.
pub(crate) fn cli(id: EngineId, state: EngineState) -> Option<CliInfo> {
    let (path, version) = match id {
        EngineId::ClaudeCode => ("/usr/local/bin/claude", "2.1.358"),
        EngineId::Codex => ("/usr/local/bin/codex", "0.180.0"),
        _ => return None,
    };
    (state != EngineState::NotInstalled).then(|| CliInfo {
        path: path.into(),
        version: Some(version.into()),
    })
}

pub(crate) fn provider(engine: EngineId) -> &'static str {
    match engine {
        EngineId::ClaudeCode | EngineId::ApiKeyAnthropic => "Anthropic",
        EngineId::Codex | EngineId::ChatGptPlan => "OpenAI",
        EngineId::LocalGemma => "Trên máy",
    }
}

pub(crate) fn next_review() -> Option<Date> {
    // Ngày cố định (30/12/2026).
    Date::from_ordinal_date(2026, 364).ok()
}

/// (câu hỏi, loại, bốn phương án với phương án đầu là đúng, trích dẫn, giải thích)
type Fixed = (
    &'static str,
    Kind,
    [&'static str; 4],
    &'static str,
    &'static str,
);

const QUESTIONS: [Fixed; 5] = [
    (
        "Trước khi thành vườn rau, góc sân có gì?",
        Kind::Detail,
        [
            "Gạch vỡ và chậu cũ",
            "Một hàng cây cao",
            "Một bể nước",
            "Bãi cỏ xanh",
        ],
        "chỉ có gạch vỡ và vài chiếc chậu cũ",
        "Đoạn đầu tả góc sân trước khi cả lớp dọn.",
    ),
    (
        "Ai đảm nhận việc ghi chép công việc của các tổ?",
        Kind::Detail,
        ["Na", "Khoa", "Vy", "Bác bảo vệ"],
        "Na xung phong ghi chép công việc của từng tổ",
        "Bài nói Na tự nhận việc này.",
    ),
    (
        "Vì sao hai bạn trực nhật đến sớm?",
        Kind::Inference,
        [
            "Để tưới trước khi trời nóng",
            "Để mở cửa thư viện",
            "Để dán lịch mới",
            "Để đón cô chủ nhiệm",
        ],
        "đến sớm để tưới nước trước khi nắng lên",
        "Tưới sớm giúp cây không bị tưới giữa lúc nắng.",
    ),
    (
        "Trong bài, từ \"ngần ngại\" gần nghĩa nhất với từ nào?",
        Kind::Vocabulary,
        ["Do dự", "Háo hức", "Giận dữ", "Tự hào"],
        "nhiều bạn ngần ngại vì chưa ai từng trồng cây",
        "Các bạn chưa chắc mình làm được nên còn do dự.",
    ),
    (
        "Ý chính của bài là gì?",
        Kind::MainIdea,
        [
            "Cả lớp cùng nhau làm nên vườn rau",
            "Cách nấu canh cải",
            "Tác hại của nắng gắt",
            "Công việc của bác bảo vệ",
        ],
        "cả lớp nấu một nồi canh từ chính số rau mình trồng",
        "Cả bài kể quá trình cả lớp làm vườn tới ngày thu hoạch.",
    ),
];

/// Bài do người dùng nhập vẫn nhận 5 câu này; căn cứ không thấy thì lấy chữ đầu bài.
pub(crate) fn questions(
    text: &str,
    level: Level,
    approved: bool,
    mut uuid: impl FnMut() -> Uuid,
) -> Vec<ReviewItem> {
    QUESTIONS
        .iter()
        .enumerate()
        .map(|(n, (stem, kind, texts, quote, explanation))| {
            let mut options: Vec<OptionView> = texts
                .iter()
                .map(|t| OptionView {
                    id: OptionId(uuid()),
                    text: (*t).into(),
                })
                .collect();
            let correct = options[0].id;
            options.rotate_right(n % 4);
            let (start, len) = match text.find(quote) {
                Some(start) => (start, quote.len()),
                None => (0, text.chars().next().map_or(0, char::len_utf8)),
            };
            ReviewItem {
                id: QuestionId(uuid()),
                content: QuestionContent {
                    stem: (*stem).into(),
                    options,
                    correct,
                    explanation: (*explanation).into(),
                    evidence: vec![Span {
                        start: start as u32,
                        end: (start + len) as u32,
                    }],
                    level,
                    kind: *kind,
                },
                status: if approved {
                    ReviewStatus::Approved
                } else {
                    ReviewStatus::Pending
                },
            }
        })
        .collect()
}

/// Một giá trị cho mỗi loại lỗi, để giao diện kiểm bảng câu chữ.
pub fn all_error_kinds() -> Vec<ErrorKind> {
    use ErrorKind as E;
    vec![
        E::FileTooLarge {
            max_bytes: 10 << 20,
        },
        E::UnsupportedFile,
        E::CorruptFile,
        E::PdfHasNoText,
        E::PdfLocked,
        E::NoTextFound,
        E::TextLength {
            words: 149,
            min: MIN_WORDS,
            max: MAX_WORDS,
        },
        E::AdultRequired,
        E::NotSignedIn,
        E::CliMissing,
        E::CliTooOld {
            found: "0.1.0".into(),
        },
        E::CliUnmeasured {
            found: "9.9.9".into(),
        },
        E::ConsentRequired,
        E::Offline,
        E::RateLimited {
            retry_after_s: Some(60),
        },
        E::Refused,
        E::TimedOut,
        E::BadModelOutput,
        E::NoUsableQuestions { dropped: 5 },
        E::Busy,
        E::EngineCrashed,
        E::NotInThisBuild,
        E::ModelMissing,
        E::ChecksumMismatch,
        E::DiskFull {
            need_bytes: 4 << 30,
        },
        E::NotEnoughMemory,
        E::SetVersionUnsupported { found: 2 },
        E::SetInvalid,
        E::NotAllApproved { pending: 1 },
        E::NotFound,
        E::PermissionDenied,
        E::Storage,
    ]
}

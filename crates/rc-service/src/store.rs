//! SQLite (design.md mục 4) và file người dùng chọn. Mỗi thay đổi nằm trong một
//! giao dịch đã ghi xuống đĩa trước khi có sự kiện `Done`.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;

use rc_contract::*;
use rc_core::setfile::{self, Provenance, SetFile, SetQuestion};
use rc_core::text::nfc;
use rc_core::{Attempt, filter, level, schedule, stats};
use rc_import::{MAX_WORDS, MIN_WORDS};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::{bundled, error};

const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = "
BEGIN IMMEDIATE;
CREATE TABLE document(
  id TEXT PRIMARY KEY, title TEXT NOT NULL, body TEXT NOT NULL,
  body_sha256 TEXT NOT NULL, source TEXT NOT NULL, created_at INTEGER NOT NULL
) STRICT;
CREATE TABLE question_set(
  id TEXT PRIMARY KEY, document_id TEXT NOT NULL REFERENCES document(id) ON DELETE CASCADE,
  origin TEXT NOT NULL CHECK(origin IN ('bundled','adult_approved','ai_draft')),
  engine TEXT, model TEXT, created_at INTEGER NOT NULL
) STRICT;
CREATE TABLE question(
  id TEXT PRIMARY KEY, set_id TEXT NOT NULL REFERENCES question_set(id) ON DELETE CASCADE,
  position INTEGER NOT NULL, stem TEXT NOT NULL, options_json TEXT NOT NULL,
  correct_option TEXT NOT NULL, explanation TEXT NOT NULL, evidence_json TEXT NOT NULL,
  level TEXT NOT NULL CHECK(level IN ('nhan_biet','thong_hieu','van_dung')),
  kind TEXT NOT NULL CHECK(kind IN ('main_idea','detail','inference','vocabulary')),
  review TEXT NOT NULL CHECK(review IN ('pending','approved','rejected')),
  UNIQUE(set_id, position)
) STRICT;
CREATE TABLE session(
  id TEXT PRIMARY KEY, kind TEXT NOT NULL CHECK(kind IN ('practice','review')),
  started_at INTEGER NOT NULL
) STRICT;
CREATE TABLE session_question(
  session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
  question_id TEXT NOT NULL REFERENCES question(id) ON DELETE CASCADE,
  position INTEGER NOT NULL, PRIMARY KEY(session_id, question_id)
) STRICT;
CREATE TABLE attempt(
  id INTEGER PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
  question_id TEXT NOT NULL REFERENCES question(id) ON DELETE CASCADE,
  chosen_option TEXT NOT NULL, correct INTEGER NOT NULL, first_try INTEGER NOT NULL,
  answered_at INTEGER NOT NULL, UNIQUE(session_id, question_id)
) STRICT;
CREATE TABLE review_item(
  question_id TEXT PRIMARY KEY REFERENCES question(id) ON DELETE CASCADE,
  step INTEGER NOT NULL CHECK(step BETWEEN 1 AND 3), due_on TEXT NOT NULL
) STRICT;
CREATE TABLE report(
  id INTEGER PRIMARY KEY,
  question_id TEXT NOT NULL REFERENCES question(id) ON DELETE CASCADE,
  reason TEXT NOT NULL, created_at INTEGER NOT NULL
) STRICT;
CREATE TABLE consent(
  engine TEXT PRIMARY KEY, notice_version INTEGER NOT NULL, granted_at INTEGER NOT NULL
) STRICT;
PRAGMA user_version = 1;
COMMIT;
";

/// Mã các bộ kèm sẵn đã từng đưa vào: bộ người dùng đã xóa không hồi lại.
/// Chỉ thêm bảng, không tăng `user_version`, nên bản app cũ vẫn mở được.
const BUNDLED_SEEN: &str =
    "CREATE TABLE IF NOT EXISTS bundled_seen(set_id TEXT PRIMARY KEY) STRICT";

/// Ngày theo giờ máy, lấy qua SQLite.
pub(crate) fn local_today() -> Date {
    Connection::open_in_memory()
        .and_then(|db| {
            db.query_row("SELECT date('now','localtime')", [], |row| {
                row.get::<_, String>(0)
            })
        })
        .ok()
        .and_then(|text| parse_date(&text))
        .unwrap_or(Date::MIN)
}

fn parse_date(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let year = parts.next()?.parse().ok()?;
    let month: u8 = parts.next()?.parse().ok()?;
    let day = parts.next()?.parse().ok()?;
    Date::from_calendar_date(year, time::Month::try_from(month).ok()?, day).ok()
}

pub(crate) fn word_count(text: &str) -> u32 {
    u32::try_from(text.split_whitespace().count()).unwrap_or(u32::MAX)
}

fn sql(_: rusqlite::Error) -> AppError {
    error(ErrorKind::Storage)
}

fn corrupt() -> AppError {
    error(ErrorKind::Storage)
}

fn file_error(failure: io::Error) -> AppError {
    error(match failure.kind() {
        io::ErrorKind::NotFound => ErrorKind::NotFound,
        io::ErrorKind::PermissionDenied => ErrorKind::PermissionDenied,
        _ => ErrorKind::Storage,
    })
}

fn uuid(text: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(text).map_err(|_| corrupt())
}

/// Bảng tên lưu trong cơ sở dữ liệu cho một enum của hợp đồng.
macro_rules! names {
    ($to:ident, $from:ident, $type:ty, $($variant:path => $name:literal),+) => {
        fn $to(value: $type) -> &'static str {
            match value { $($variant => $name),+ }
        }
        fn $from(name: &str) -> Result<$type, AppError> {
            match name { $($name => Ok($variant),)+ _ => Err(corrupt()) }
        }
    };
}

names!(source_name, source_from, SourceKind,
    SourceKind::Paste => "paste", SourceKind::Pdf => "pdf", SourceKind::Image => "image",
    SourceKind::Bundled => "bundled", SourceKind::SetFile => "set_file");
names!(origin_name, origin_from, SetOrigin,
    SetOrigin::Bundled => "bundled", SetOrigin::AdultApproved => "adult_approved",
    SetOrigin::AiDraft => "ai_draft");
names!(level_name, level_from, Level,
    Level::NhanBiet => "nhan_biet", Level::ThongHieu => "thong_hieu",
    Level::VanDung => "van_dung");
names!(kind_name, kind_from, Kind,
    Kind::MainIdea => "main_idea", Kind::Detail => "detail",
    Kind::Inference => "inference", Kind::Vocabulary => "vocabulary");
names!(review_name, review_from, ReviewStatus,
    ReviewStatus::Pending => "pending", ReviewStatus::Approved => "approved",
    ReviewStatus::Rejected => "rejected");
names!(session_name, session_from, SessionKind,
    SessionKind::Practice => "practice", SessionKind::Review => "review");
names!(engine_name, engine_from, EngineId,
    EngineId::ClaudeCode => "claude_code", EngineId::Codex => "codex",
    EngineId::ChatGptPlan => "chatgpt_plan", EngineId::ApiKeyAnthropic => "api_key_anthropic",
    EngineId::LocalGemma => "local_gemma");

fn reason_name(reason: ReportReason) -> &'static str {
    match reason {
        ReportReason::WrongAnswer => "wrong_answer",
        ReportReason::TwoAnswers => "two_answers",
        ReportReason::WrongEvidence => "wrong_evidence",
        ReportReason::Unsuitable => "unsuitable",
        ReportReason::Other => "other",
    }
}

struct Question {
    id: QuestionId,
    content: QuestionContent,
    status: ReviewStatus,
}

const QUESTION_COLUMNS: &str =
    "id, stem, options_json, correct_option, explanation, evidence_json, level, kind, review";

fn question(row: &Row) -> Result<Question, AppError> {
    let text = |i: usize| row.get::<_, String>(i).map_err(sql);
    let options: Vec<(String, String)> = serde_json::from_str(&text(2)?).map_err(|_| corrupt())?;
    let evidence: Vec<(u32, u32)> = serde_json::from_str(&text(5)?).map_err(|_| corrupt())?;
    Ok(Question {
        id: QuestionId(uuid(&text(0)?)?),
        content: QuestionContent {
            stem: text(1)?,
            options: options
                .into_iter()
                .map(|(id, text)| {
                    Ok(OptionView {
                        id: OptionId(uuid(&id)?),
                        text,
                    })
                })
                .collect::<Result<_, AppError>>()?,
            correct: OptionId(uuid(&text(3)?)?),
            explanation: text(4)?,
            evidence: evidence
                .into_iter()
                .map(|(start, end)| Span { start, end })
                .collect(),
            level: level_from(&text(6)?)?,
            kind: kind_from(&text(7)?)?,
        },
        status: review_from(&text(8)?)?,
    })
}

fn options_json(content: &QuestionContent) -> String {
    let options: Vec<_> = content
        .options
        .iter()
        .map(|o| (o.id.0.to_string(), &o.text))
        .collect();
    json!(options).to_string()
}

fn evidence_json(content: &QuestionContent) -> String {
    let evidence: Vec<_> = content.evidence.iter().map(|s| (s.start, s.end)).collect();
    json!(evidence).to_string()
}

fn insert_document(
    db: &Connection,
    title: &str,
    text: &str,
    source: SourceKind,
) -> Result<DocumentId, AppError> {
    let id = DocumentId(Uuid::new_v4());
    let digest: String = Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    db.execute(
        "INSERT INTO document VALUES (?1, ?2, ?3, ?4, ?5, unixepoch())",
        params![id.0.to_string(), title, text, digest, source_name(source)],
    )
    .map_err(sql)?;
    Ok(id)
}

#[allow(clippy::too_many_arguments)]
fn insert_set<'a>(
    db: &Connection,
    set: SetId,
    document: DocumentId,
    origin: SetOrigin,
    engine: Option<&str>,
    model: Option<&str>,
    status: ReviewStatus,
    questions: impl Iterator<Item = (QuestionId, &'a QuestionContent)>,
) -> Result<(), AppError> {
    db.execute(
        "INSERT INTO question_set VALUES (?1, ?2, ?3, ?4, ?5, unixepoch())",
        params![
            set.0.to_string(),
            document.0.to_string(),
            origin_name(origin),
            engine,
            model
        ],
    )
    .map_err(sql)?;
    for (position, (id, content)) in questions.enumerate() {
        db.execute(
            "INSERT INTO question VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                id.0.to_string(),
                set.0.to_string(),
                position as i64,
                content.stem,
                options_json(content),
                content.correct.0.to_string(),
                content.explanation,
                evidence_json(content),
                level_name(content.level),
                kind_name(content.kind),
                review_name(status),
            ],
        )
        .map_err(sql)?;
    }
    Ok(())
}

/// Ghi trọn file rồi mới đặt vào chỗ, không để lại file dở.
fn write_file(path: &Path, bytes: &[u8]) -> Result<u64, AppError> {
    let directory = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let mut file = tempfile::NamedTempFile::new_in(directory).map_err(file_error)?;
    file.write_all(bytes).map_err(file_error)?;
    file.as_file().sync_all().map_err(file_error)?;
    file.persist(path).map_err(|e| file_error(e.error))?;
    Ok(bytes.len() as u64)
}

/// File vào là không tin: chỉ đọc file thường, có giới hạn kích thước.
fn read_file(path: &Path) -> Result<Vec<u8>, AppError> {
    if !fs::metadata(path).map_err(file_error)?.is_file() {
        return Err(error(ErrorKind::UnsupportedFile));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(file_error)?
        .take(setfile::MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(file_error)?;
    if bytes.len() as u64 > setfile::MAX_BYTES {
        return Err(error(ErrorKind::FileTooLarge {
            max_bytes: setfile::MAX_BYTES,
        }));
    }
    Ok(bytes)
}

fn derived_id(parts: &[&[u8]]) -> Uuid {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part);
    }
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&hash.finalize()[..16]);
    uuid::Builder::from_random_bytes(bytes).into_uuid()
}

fn remapped(set: SetId, id: QuestionId) -> QuestionId {
    QuestionId(derived_id(&[set.0.as_bytes(), id.0.as_bytes()]))
}

pub(crate) struct Store(Connection);

impl Store {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(file_error)?;
        }
        let db = Connection::open(path).map_err(sql)?;
        let version: i64 = db
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(sql)?;
        // Bản mới hơn thì báo lỗi, không ghi đè.
        if version > SCHEMA_VERSION {
            return Err(error(ErrorKind::Storage));
        }
        db.execute_batch(
            "PRAGMA foreign_keys = ON; PRAGMA synchronous = FULL; PRAGMA fullfsync = ON; \
             PRAGMA secure_delete = ON;",
        )
        .map_err(sql)?;
        if version == 0 {
            db.execute_batch(SCHEMA).map_err(sql)?;
        }
        let mut store = Self(db);
        store.seed_bundled()?;
        Ok(store)
    }

    /// Đưa mỗi bộ kèm sẵn vào đúng một lần, tất cả trong một giao dịch.
    /// Bộ đã có cùng mã (người dùng tự nhập trước đó) được giữ nguyên.
    fn seed_bundled(&mut self) -> Result<(), AppError> {
        self.0.execute_batch(BUNDLED_SEEN).map_err(sql)?;
        let files = bundled::SETS
            .iter()
            .map(|json| setfile::read(json.as_bytes()).map_err(error))
            .collect::<Result<Vec<_>, _>>()?;
        let tx = self.0.unchecked_transaction().map_err(sql)?;
        for file in files {
            let id = file.set_id.0.to_string();
            let added = tx
                .execute("INSERT OR IGNORE INTO bundled_seen VALUES (?1)", [&id])
                .map_err(sql)?;
            if added == 0 || self.exists("question_set", file.set_id.0)? {
                continue;
            }
            self.insert_file(
                &tx,
                file.set_id,
                &file,
                SourceKind::Bundled,
                SetOrigin::Bundled,
                false,
            )?;
        }
        tx.commit().map_err(sql)
    }

    fn list<T>(
        &self,
        query: &str,
        values: impl rusqlite::Params,
        map: impl Fn(&Row) -> Result<T, AppError>,
    ) -> Result<Vec<T>, AppError> {
        let mut statement = self.0.prepare(query).map_err(sql)?;
        let mut rows = statement.query(values).map_err(sql)?;
        let mut found = Vec::new();
        while let Some(row) = rows.next().map_err(sql)? {
            found.push(map(row)?);
        }
        Ok(found)
    }

    pub fn save_document(
        &mut self,
        title: &str,
        text: &str,
        source: SourceKind,
    ) -> Result<Document, AppError> {
        let text = nfc(text);
        let words = word_count(&text);
        if !(MIN_WORDS..=MAX_WORDS).contains(&words) {
            return Err(error(ErrorKind::TextLength {
                words,
                min: MIN_WORDS,
                max: MAX_WORDS,
            }));
        }
        let title = match title.trim() {
            "" => "Bài đọc",
            title => title,
        };
        let id = insert_document(&self.0, title, &text, source)?;
        self.document(id)
    }

    pub fn document(&self, id: DocumentId) -> Result<Document, AppError> {
        self.list(
            "SELECT title, body, source FROM document WHERE id = ?1",
            [id.0.to_string()],
            |row| {
                Ok(Document {
                    id,
                    title: row.get(0).map_err(sql)?,
                    text: row.get(1).map_err(sql)?,
                    source: source_from(&row.get::<_, String>(2).map_err(sql)?)?,
                })
            },
        )?
        .pop()
        .ok_or_else(|| error(ErrorKind::NotFound))
    }

    pub fn documents(&self) -> Result<Vec<DocumentSummary>, AppError> {
        self.list(
            "SELECT id, title, body,
                    (SELECT COUNT(*) FROM question_set s WHERE s.document_id = d.id), source
             FROM document d ORDER BY d.rowid",
            [],
            |row| {
                Ok(DocumentSummary {
                    id: DocumentId(uuid(&row.get::<_, String>(0).map_err(sql)?)?),
                    title: row.get(1).map_err(sql)?,
                    words: word_count(&row.get::<_, String>(2).map_err(sql)?),
                    sets: row.get(3).map_err(sql)?,
                    source: source_from(&row.get::<_, String>(4).map_err(sql)?)?,
                })
            },
        )
    }

    pub fn delete_document(&mut self, id: DocumentId) -> Result<(), AppError> {
        match self
            .0
            .execute("DELETE FROM document WHERE id = ?1", [id.0.to_string()])
            .map_err(sql)?
        {
            0 => Err(error(ErrorKind::NotFound)),
            _ => Ok(()),
        }
    }

    pub fn consented(&self) -> Result<HashSet<EngineId>, AppError> {
        Ok(self
            .list(
                "SELECT engine FROM consent WHERE notice_version = ?1",
                [CONSENT_NOTICE_VERSION],
                |row| engine_from(&row.get::<_, String>(0).map_err(sql)?),
            )?
            .into_iter()
            .collect())
    }

    pub fn record_consent(&mut self, engine: EngineId, notice: u32) -> Result<(), AppError> {
        self.0
            .execute(
                "INSERT OR REPLACE INTO consent VALUES (?1, ?2, unixepoch())",
                params![engine_name(engine), notice],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn revoke_consent(&mut self, engine: EngineId) -> Result<(), AppError> {
        self.0
            .execute(
                "DELETE FROM consent WHERE engine = ?1",
                [engine_name(engine)],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn add_draft(
        &mut self,
        document: DocumentId,
        engine: EngineId,
        model: Option<&str>,
        questions: &[QuestionContent],
    ) -> Result<SetId, AppError> {
        // Bài có thể đã bị xóa trong lúc engine chạy.
        self.document(document)?;
        let id = SetId(Uuid::new_v4());
        let tx = self.0.transaction().map_err(sql)?;
        insert_set(
            &tx,
            id,
            document,
            SetOrigin::AiDraft,
            Some(engine_name(engine)),
            model,
            ReviewStatus::Pending,
            questions.iter().map(|q| (QuestionId(Uuid::new_v4()), q)),
        )?;
        tx.commit().map_err(sql)?;
        Ok(id)
    }

    fn summaries(&self, only: Option<SetId>) -> Result<Vec<SetSummary>, AppError> {
        self.list(
            "SELECT s.id, s.document_id, d.title, s.origin,
                    (SELECT COUNT(*) FROM question q WHERE q.set_id = s.id AND q.review <> 'rejected'),
                    (SELECT COUNT(*) FROM question q WHERE q.set_id = s.id AND q.review = 'approved')
             FROM question_set s JOIN document d ON d.id = s.document_id
             WHERE ?1 IS NULL OR s.id = ?1 ORDER BY s.rowid",
            [only.map(|id| id.0.to_string())],
            |row| {
                Ok(SetSummary {
                    id: SetId(uuid(&row.get::<_, String>(0).map_err(sql)?)?),
                    document: DocumentId(uuid(&row.get::<_, String>(1).map_err(sql)?)?),
                    title: row.get(2).map_err(sql)?,
                    origin: origin_from(&row.get::<_, String>(3).map_err(sql)?)?,
                    questions: row.get(4).map_err(sql)?,
                    approved: row.get(5).map_err(sql)?,
                })
            },
        )
    }

    fn summary(&self, id: SetId) -> Result<SetSummary, AppError> {
        self.summaries(Some(id))?
            .pop()
            .ok_or_else(|| error(ErrorKind::NotFound))
    }

    pub fn sets(&self, adult: bool) -> Result<Vec<SetSummary>, AppError> {
        let mut sets = self.summaries(None)?;
        sets.retain(|set| adult || set.origin != SetOrigin::AiDraft);
        Ok(sets)
    }

    fn questions(&self, set: SetId) -> Result<Vec<Question>, AppError> {
        self.list(
            &format!("SELECT {QUESTION_COLUMNS} FROM question WHERE set_id = ?1 ORDER BY position"),
            [set.0.to_string()],
            question,
        )
    }

    /// Câu hỏi kèm bộ chứa nó.
    fn find_question(&self, id: QuestionId) -> Result<(SetId, Question), AppError> {
        self.list(
            &format!("SELECT {QUESTION_COLUMNS}, set_id FROM question WHERE id = ?1"),
            [id.0.to_string()],
            |row| {
                let set = SetId(uuid(&row.get::<_, String>(9).map_err(sql)?)?);
                Ok((set, question(row)?))
            },
        )?
        .pop()
        .ok_or_else(|| error(ErrorKind::NotFound))
    }

    pub fn review_set(&self, id: SetId) -> Result<ReviewSet, AppError> {
        Ok(ReviewSet {
            summary: self.summary(id)?,
            questions: self
                .questions(id)?
                .into_iter()
                .map(|q| ReviewItem {
                    id: q.id,
                    content: q.content,
                    status: q.status,
                })
                .collect(),
        })
    }

    pub fn review(&mut self, id: QuestionId, decision: Decision) -> Result<(), AppError> {
        let (set, current) = self.find_question(id)?;
        let (status, content) = match decision {
            Decision::Approve => (ReviewStatus::Approved, current.content),
            Decision::Reject => (ReviewStatus::Rejected, current.content),
            Decision::Edit(content) => {
                let document = self.document(self.summary(set)?.document)?;
                filter::check_content(&document.text, &content)
                    .map_err(|_| error(ErrorKind::SetInvalid))?;
                (ReviewStatus::Pending, content)
            }
        };
        let tx = self.0.transaction().map_err(sql)?;
        tx.execute(
            "UPDATE question SET stem = ?2, options_json = ?3, correct_option = ?4,
                    explanation = ?5, evidence_json = ?6, level = ?7, kind = ?8, review = ?9
             WHERE id = ?1",
            params![
                id.0.to_string(),
                content.stem,
                options_json(&content),
                content.correct.0.to_string(),
                content.explanation,
                evidence_json(&content),
                level_name(content.level),
                kind_name(content.kind),
                review_name(status),
            ],
        )
        .map_err(sql)?;
        tx.execute(
            "UPDATE question_set SET origin = CASE
               WHEN NOT EXISTS(SELECT 1 FROM question WHERE set_id = ?1 AND review = 'pending')
                AND EXISTS(SELECT 1 FROM question WHERE set_id = ?1 AND review = 'approved')
               THEN CASE origin WHEN 'bundled' THEN 'bundled' ELSE 'adult_approved' END
               ELSE 'ai_draft' END
             WHERE id = ?1",
            [set.0.to_string()],
        )
        .map_err(sql)?;
        tx.commit().map_err(sql)
    }

    pub fn export_set(&self, id: SetId, path: &Path, today: Date) -> Result<u64, AppError> {
        let summary = self.summary(id)?;
        let questions = self.questions(id)?;
        let pending = questions
            .iter()
            .filter(|q| q.status == ReviewStatus::Pending)
            .count() as u32;
        if pending > 0 {
            return Err(error(ErrorKind::NotAllApproved { pending }));
        }
        let document = self.document(summary.document)?;
        let (engine, model): (Option<String>, Option<String>) = self
            .0
            .query_row(
                "SELECT engine, model FROM question_set WHERE id = ?1",
                [id.0.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(sql)?;
        let file = SetFile {
            set_id: id,
            title: document.title.clone(),
            document_title: document.title,
            text: document.text,
            provenance: Provenance {
                ai_generated: engine.is_some(),
                engine,
                model,
                reviewed_on: today,
            },
            questions: questions
                .into_iter()
                .filter(|q| q.status == ReviewStatus::Approved)
                .map(|q| SetQuestion {
                    id: q.id,
                    content: q.content,
                })
                .collect(),
        };
        let bytes = setfile::write(&file).map_err(error)?;
        write_file(path, &bytes)
    }

    fn exists(&self, table: &str, id: Uuid) -> Result<bool, AppError> {
        self.0
            .query_row(
                &format!("SELECT 1 FROM {table} WHERE id = ?1"),
                [id.to_string()],
                |_| Ok(()),
            )
            .optional()
            .map(|found| found.is_some())
            .map_err(sql)
    }

    /// Cùng `set_id` cùng nội dung thì không tạo bản thứ hai; khác nội dung thì
    /// tạo bộ mới với ID suy ra từ nội dung, nên nhập lại vẫn chỉ có một.
    pub fn import_set(&mut self, path: &Path) -> Result<SetSummary, AppError> {
        let file = setfile::read(&read_file(path)?).map_err(error)?;
        // Chỉ nội dung học sinh thấy: bỏ tiêu đề file và nguồn gốc.
        let fingerprint = setfile::write(&SetFile {
            title: file.document_title.clone(),
            provenance: Provenance {
                ai_generated: false,
                engine: None,
                model: None,
                reviewed_on: Date::MIN.replace_year(2000).map_err(|_| corrupt())?,
            },
            ..file.clone()
        })
        .map_err(error)?;

        let mut set = file.set_id;
        while self.exists("question_set", set.0)? {
            if self.same_content(set, &file)? {
                self.approve(set)?;
                return self.summary(set);
            }
            set = SetId(derived_id(&[set.0.as_bytes(), &fingerprint]));
        }
        let tx = self.0.unchecked_transaction().map_err(sql)?;
        self.insert_file(
            &tx,
            set,
            &file,
            SourceKind::SetFile,
            SetOrigin::AdultApproved,
            set != file.set_id,
        )?;
        tx.commit().map_err(sql)?;
        self.summary(set)
    }

    /// Ghi bài và câu của một file đã kiểm. Mã câu đã có nơi khác (hoặc `remap`)
    /// thì đổi sang mã suy ra từ bộ.
    fn insert_file(
        &self,
        db: &Connection,
        set: SetId,
        file: &SetFile,
        source: SourceKind,
        origin: SetOrigin,
        remap: bool,
    ) -> Result<(), AppError> {
        let mut collides = remap;
        for q in &file.questions {
            collides = collides || self.exists("question", q.id.0)?;
        }
        let engine = file
            .provenance
            .engine
            .clone()
            .or_else(|| file.provenance.ai_generated.then(|| "unknown".to_owned()));
        let document = insert_document(db, &file.document_title, &file.text, source)?;
        insert_set(
            db,
            set,
            document,
            origin,
            engine.as_deref(),
            file.provenance.model.as_deref(),
            ReviewStatus::Approved,
            file.questions.iter().map(|q| {
                let id = if collides { remapped(set, q.id) } else { q.id };
                (id, &q.content)
            }),
        )
    }

    fn same_content(&self, set: SetId, file: &SetFile) -> Result<bool, AppError> {
        let document = self.document(self.summary(set)?.document)?;
        let stored = self.questions(set)?;
        let matches = |kept: Vec<&Question>| {
            kept.len() == file.questions.len()
                && kept.iter().zip(&file.questions).all(|(old, new)| {
                    (old.id == new.id || old.id == remapped(set, new.id))
                        && old.content == new.content
                })
        };
        // File xuất trước khi bỏ câu khớp mọi câu đã lưu; file xuất sau đó chỉ
        // khớp các câu chưa bỏ.
        let live = stored.iter().filter(|q| q.status != ReviewStatus::Rejected);
        Ok(document.title == file.document_title
            && document.text == file.text
            && (matches(stored.iter().collect()) || matches(live.collect())))
    }

    /// File hợp lệ đã được người lớn duyệt đúng nội dung này.
    fn approve(&mut self, set: SetId) -> Result<(), AppError> {
        let tx = self.0.transaction().map_err(sql)?;
        tx.execute(
            "UPDATE question SET review = 'approved' WHERE set_id = ?1 AND review = 'pending'",
            [set.0.to_string()],
        )
        .map_err(sql)?;
        tx.execute(
            "UPDATE question_set SET origin = 'adult_approved'
             WHERE id = ?1 AND origin = 'ai_draft'
               AND EXISTS(SELECT 1 FROM question WHERE set_id = ?1 AND review = 'approved')",
            [set.0.to_string()],
        )
        .map_err(sql)?;
        tx.commit().map_err(sql)
    }

    /// Mọi câu trả lời, đúng thứ tự trả lời.
    fn history(&self) -> Result<Vec<Attempt>, AppError> {
        self.list(
            "SELECT a.question_id, q.level, q.kind, s.kind, a.correct
             FROM attempt a JOIN question q ON q.id = a.question_id
             JOIN session s ON s.id = a.session_id ORDER BY a.id",
            [],
            |row| {
                let text = |i: usize| row.get::<_, String>(i).map_err(sql);
                Ok(Attempt {
                    question: QuestionId(uuid(&text(0)?)?),
                    level: level_from(&text(1)?)?,
                    kind: kind_from(&text(2)?)?,
                    session: session_from(&text(3)?)?,
                    correct: row.get(4).map_err(sql)?,
                })
            },
        )
    }

    fn reported(&self) -> Result<HashSet<QuestionId>, AppError> {
        Ok(self
            .list("SELECT question_id FROM report", [], |row| {
                Ok(QuestionId(uuid(&row.get::<_, String>(0).map_err(sql)?)?))
            })?
            .into_iter()
            .collect())
    }

    /// Lưu lượt và trả câu hỏi không kèm đáp án, phương án xoay theo số lần đã trả lời.
    fn open_session(
        &mut self,
        kind: SessionKind,
        ids: &[QuestionId],
    ) -> Result<SessionView, AppError> {
        let history = self.history()?;
        let mut questions = Vec::new();
        for &id in ids {
            let (set, found) = self.find_question(id)?;
            let summary = self.summary(set)?;
            let answered = history.iter().filter(|a| a.question == id).count() as u32;
            questions.push(QuestionView {
                id,
                document: summary.document,
                stem: found.content.stem,
                options: schedule::option_order(&found.content.options, answered),
                level: found.content.level,
                origin: summary.origin,
            });
        }
        let session = SessionId(Uuid::new_v4());
        let tx = self.0.transaction().map_err(sql)?;
        tx.execute(
            "INSERT INTO session VALUES (?1, ?2, unixepoch())",
            params![session.0.to_string(), session_name(kind)],
        )
        .map_err(sql)?;
        for (position, id) in ids.iter().enumerate() {
            tx.execute(
                "INSERT INTO session_question VALUES (?1, ?2, ?3)",
                params![session.0.to_string(), id.0.to_string(), position as i64],
            )
            .map_err(sql)?;
        }
        tx.commit().map_err(sql)?;
        Ok(SessionView {
            id: session,
            kind,
            questions,
        })
    }

    pub fn start_practice(&mut self, set: SetId) -> Result<SessionView, AppError> {
        let summary = self.summary(set)?;
        let questions = self.questions(set)?;
        if summary.origin == SetOrigin::AiDraft {
            let pending = questions
                .iter()
                .filter(|q| q.status == ReviewStatus::Pending)
                .count() as u32;
            return Err(error(ErrorKind::NotAllApproved { pending }));
        }
        let available: Vec<_> = questions
            .iter()
            .filter(|q| q.status != ReviewStatus::Rejected)
            .map(|q| (q.id, q.content.level))
            .collect();
        let ids = level::select(
            &available,
            level::current_level(&self.history()?),
            &self.reported()?,
        );
        self.open_session(SessionKind::Practice, &ids)
    }

    /// Câu tới hạn ôn, hạn cũ trước; bỏ câu đã báo sai và câu chưa duyệt.
    fn due(&self, today: Date) -> Result<Vec<QuestionId>, AppError> {
        self.list(
            "SELECT r.question_id FROM review_item r
             JOIN question q ON q.id = r.question_id
             JOIN question_set s ON s.id = q.set_id
             WHERE r.due_on <= ?1 AND q.review <> 'rejected' AND s.origin <> 'ai_draft'
               AND NOT EXISTS(SELECT 1 FROM report p WHERE p.question_id = q.id)
             ORDER BY r.due_on, q.rowid",
            [today.to_string()],
            |row| Ok(QuestionId(uuid(&row.get::<_, String>(0).map_err(sql)?)?)),
        )
    }

    pub fn start_review(&mut self, today: Date) -> Result<SessionView, AppError> {
        let mut ids = self.due(today)?;
        ids.truncate(level::SESSION_SIZE);
        self.open_session(SessionKind::Review, &ids)
    }

    fn review_state(&self, id: QuestionId) -> Result<Option<schedule::ReviewState>, AppError> {
        Ok(self
            .list(
                "SELECT step, due_on FROM review_item WHERE question_id = ?1",
                [id.0.to_string()],
                |row| {
                    Ok(schedule::ReviewState {
                        step: row.get(0).map_err(sql)?,
                        due_on: parse_date(&row.get::<_, String>(1).map_err(sql)?)
                            .ok_or_else(corrupt)?,
                    })
                },
            )?
            .pop())
    }

    /// Lần trả lời đầu của một lượt là lần được tính; gửi lại nhận đúng kết quả đó.
    pub fn answer(
        &mut self,
        session: SessionId,
        question: QuestionId,
        option: OptionId,
        today: Date,
    ) -> Result<AnswerResult, AppError> {
        let keys = params![session.0.to_string(), question.0.to_string()];
        self.0
            .query_row(
                "SELECT 1 FROM session_question WHERE session_id = ?1 AND question_id = ?2",
                keys,
                |_| Ok(()),
            )
            .optional()
            .map_err(sql)?
            .ok_or_else(|| error(ErrorKind::NotFound))?;
        let (_, found) = self.find_question(question)?;
        let stored: Option<bool> = self
            .0
            .query_row(
                "SELECT correct FROM attempt WHERE session_id = ?1 AND question_id = ?2",
                keys,
                |row| row.get(0),
            )
            .optional()
            .map_err(sql)?;
        let correct = match stored {
            Some(correct) => correct,
            None => {
                if !found.content.options.iter().any(|o| o.id == option) {
                    return Err(error(ErrorKind::NotFound));
                }
                let correct = option == found.content.correct;
                let next = schedule::after_answer(self.review_state(question)?, correct, today);
                let tx = self.0.transaction().map_err(sql)?;
                tx.execute(
                    "INSERT INTO attempt(session_id, question_id, chosen_option, correct,
                                         first_try, answered_at)
                     VALUES (?1, ?2, ?3, ?4,
                             NOT EXISTS(SELECT 1 FROM attempt WHERE question_id = ?2),
                             unixepoch())",
                    params![
                        session.0.to_string(),
                        question.0.to_string(),
                        option.0.to_string(),
                        correct
                    ],
                )
                .map_err(sql)?;
                match next {
                    Some(state) => tx.execute(
                        "INSERT OR REPLACE INTO review_item VALUES (?1, ?2, ?3)",
                        params![question.0.to_string(), state.step, state.due_on.to_string()],
                    ),
                    None => tx.execute(
                        "DELETE FROM review_item WHERE question_id = ?1",
                        [question.0.to_string()],
                    ),
                }
                .map_err(sql)?;
                tx.commit().map_err(sql)?;
                correct
            }
        };
        Ok(AnswerResult {
            correct,
            correct_option: found.content.correct,
            explanation: found.content.explanation,
            evidence: found.content.evidence,
            level_after: level::current_level(&self.history()?),
            next_review: self.review_state(question)?.map(|state| state.due_on),
        })
    }

    pub fn report(&mut self, id: QuestionId, reason: ReportReason) -> Result<(), AppError> {
        self.find_question(id)?;
        self.0
            .execute(
                "INSERT INTO report(question_id, reason, created_at) VALUES (?1, ?2, unixepoch())",
                params![id.0.to_string(), reason_name(reason)],
            )
            .map_err(sql)?;
        Ok(())
    }

    pub fn analytics(&self, today: Date) -> Result<Analytics, AppError> {
        let due = u32::try_from(self.due(today)?.len()).unwrap_or(u32::MAX);
        Ok(stats::analytics(&self.history()?, due))
    }

    /// Chỉ dữ liệu làm bài: không khóa, không engine, không sự đồng ý.
    pub fn export_student(&self, path: &Path) -> Result<u64, AppError> {
        let text = |row: &Row, i: usize| row.get::<_, String>(i).map_err(sql);
        let number = |row: &Row, i: usize| row.get::<_, i64>(i).map_err(sql);
        let answers = self.list(
            "SELECT d.title, q.stem, q.options_json, a.chosen_option, a.correct, a.answered_at
             FROM attempt a JOIN question q ON q.id = a.question_id
             JOIN question_set s ON s.id = q.set_id
             JOIN document d ON d.id = s.document_id ORDER BY a.id",
            [],
            |row| {
                let options: Vec<(String, String)> =
                    serde_json::from_str(&text(row, 2)?).map_err(|_| corrupt())?;
                let chosen = text(row, 3)?;
                let chosen = options.into_iter().find(|o| o.0 == chosen).map(|o| o.1);
                Ok(json!({"document": text(row, 0)?, "question": text(row, 1)?,
                    "chosen": chosen, "correct": number(row, 4)? != 0,
                    "answered_at": number(row, 5)?}))
            },
        )?;
        let reviews = self.list(
            "SELECT q.stem, r.step, r.due_on FROM review_item r
             JOIN question q ON q.id = r.question_id ORDER BY r.due_on, q.rowid",
            [],
            |row| {
                Ok(json!({"question": text(row, 0)?, "step": number(row, 1)?,
                    "due_on": text(row, 2)?}))
            },
        )?;
        let reports = self.list(
            "SELECT q.stem, p.reason, p.created_at FROM report p
             JOIN question q ON q.id = p.question_id ORDER BY p.id",
            [],
            |row| {
                Ok(json!({"question": text(row, 0)?, "reason": text(row, 1)?,
                    "created_at": number(row, 2)?}))
            },
        )?;
        let data = json!({"answers": answers, "reviews": reviews, "reports": reports});
        let bytes = serde_json::to_vec_pretty(&data).map_err(|_| corrupt())?;
        write_file(path, &bytes)
    }

    pub fn delete_student_data(&mut self) -> Result<(), AppError> {
        let tx = self.0.transaction().map_err(sql)?;
        tx.execute_batch(
            "DELETE FROM attempt; DELETE FROM review_item; DELETE FROM report; DELETE FROM session;",
        )
        .map_err(sql)?;
        tx.commit().map_err(sql)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_list_reports_each_source() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(&dir.path().join("t.sqlite")).unwrap();
        let seeded = store.documents().unwrap();
        assert!(!seeded.is_empty());
        assert!(seeded.iter().all(|d| d.source == SourceKind::Bundled));

        let text = "chữ ".repeat(MIN_WORDS as usize);
        for source in [
            SourceKind::Paste,
            SourceKind::Pdf,
            SourceKind::Image,
            SourceKind::SetFile,
        ] {
            let id = store.save_document("t", &text, source).unwrap().id;
            let listed = store.documents().unwrap();
            assert_eq!(listed.iter().find(|d| d.id == id).unwrap().source, source);
        }
    }
}

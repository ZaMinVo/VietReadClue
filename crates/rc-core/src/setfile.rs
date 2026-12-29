//! Đọc ghi file `.readclue` (design.md mục 5). File vào là không tin.

use std::collections::{HashMap, HashSet};
use std::io::{self, Write};

use rc_contract::{
    Date, ErrorKind, OptionId, OptionView, QuestionContent, QuestionId, SetId, Span, Uuid,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::filter::{check_with_paragraphs, significant_words, similar_word_sets, slice};
use crate::text::paragraphs;
use crate::wire::{Kind, Level, Object};

pub const VERSION: u32 = 1;
pub const MAX_BYTES: u64 = 10 * 1024 * 1024;
const FORMAT: &str = "readclue-set";

/// Chỉ chứa câu đã được duyệt, nên không có trường trạng thái duyệt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetFile {
    pub set_id: SetId,
    pub title: String,
    pub document_title: String,
    /// NFC. `Span` của căn cứ là vị trí byte trong chuỗi này.
    pub text: String,
    pub provenance: Provenance,
    pub questions: Vec<SetQuestion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provenance {
    pub ai_generated: bool,
    pub engine: Option<String>,
    pub model: Option<String>,
    pub reviewed_on: Date,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetQuestion {
    pub id: QuestionId,
    pub content: QuestionContent,
}

/// Không ghi ra file mà `read` sẽ từ chối.
pub fn write(set: &SetFile) -> Result<Vec<u8>, ErrorKind> {
    validate(set)?;
    let questions = set
        .questions
        .iter()
        .map(|q| {
            let evidence = q
                .content
                .evidence
                .iter()
                .map(|&span| {
                    let quote = slice(&set.text, span).ok_or(ErrorKind::SetInvalid)?;
                    Ok(Object(FileEvidence {
                        start: span.start,
                        end: span.end,
                        quote: quote.into(),
                    }))
                })
                .collect::<Result<_, ErrorKind>>()?;
            Ok(Object(FileQuestion {
                id: q.id.0.to_string(),
                stem: q.content.stem.clone(),
                options: q
                    .content
                    .options
                    .iter()
                    .map(|o| {
                        Object(FileOption {
                            id: o.id.0.to_string(),
                            text: o.text.clone(),
                        })
                    })
                    .collect(),
                correct: q.content.correct.0.to_string(),
                explanation: q.content.explanation.clone(),
                evidence,
                level: q.content.level.into(),
                kind: q.content.kind.into(),
            }))
        })
        .collect::<Result<_, ErrorKind>>()?;
    let wire = File {
        format: FORMAT.into(),
        version: VERSION,
        set_id: set.set_id.0.to_string(),
        title: set.title.clone(),
        document: Object(FileDocument {
            title: set.document_title.clone(),
            text: set.text.clone(),
            sha256: checksum(&set.text),
        }),
        provenance: Object(FileProvenance {
            ai_generated: set.provenance.ai_generated,
            engine: set.provenance.engine.clone(),
            model: set.provenance.model.clone(),
            human_review: HumanReview::AllApproved,
            reviewed_on: set.provenance.reviewed_on.to_string(),
        }),
        questions,
    };
    let mut bytes = BoundedBuffer::default();
    serde_json::to_writer(&mut bytes, &wire).map_err(|_| {
        if bytes.too_large {
            size_error()
        } else {
            ErrorKind::SetInvalid
        }
    })?;
    Ok(bytes.data)
}

/// Nhập trọn vẹn hoặc không: trả lỗi nếu bất kỳ phần nào sai.
pub fn read(bytes: &[u8]) -> Result<SetFile, ErrorKind> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(size_error());
    }
    let Object(header): Object<Header> = parse(bytes)?;
    if header.format != FORMAT || header.version == 0 {
        return Err(ErrorKind::SetInvalid);
    }
    if header.version > VERSION {
        return Err(ErrorKind::SetVersionUnsupported {
            found: header.version,
        });
    }

    let Object(file): Object<File> = parse(bytes)?;
    let document = file.document.0;
    let provenance = file.provenance.0;
    if document.sha256 != checksum(&document.text) {
        return Err(ErrorKind::SetInvalid);
    }
    let questions = file
        .questions
        .into_iter()
        .map(|Object(q)| {
            let evidence = q
                .evidence
                .into_iter()
                .map(|Object(e)| {
                    let span = Span {
                        start: e.start,
                        end: e.end,
                    };
                    if slice(&document.text, span) != Some(e.quote.as_str()) {
                        return Err(ErrorKind::SetInvalid);
                    }
                    Ok(span)
                })
                .collect::<Result<_, ErrorKind>>()?;
            let options = q
                .options
                .into_iter()
                .map(|Object(o)| {
                    Ok(OptionView {
                        id: OptionId(uuid(&o.id)?),
                        text: o.text,
                    })
                })
                .collect::<Result<_, ErrorKind>>()?;
            Ok(SetQuestion {
                id: QuestionId(uuid(&q.id)?),
                content: QuestionContent {
                    stem: q.stem,
                    options,
                    correct: OptionId(uuid(&q.correct)?),
                    explanation: q.explanation,
                    evidence,
                    level: q.level.into(),
                    kind: q.kind.into(),
                },
            })
        })
        .collect::<Result<_, ErrorKind>>()?;
    let set = SetFile {
        set_id: SetId(uuid(&file.set_id)?),
        title: file.title,
        document_title: document.title,
        text: document.text,
        provenance: Provenance {
            ai_generated: provenance.ai_generated,
            engine: provenance.engine,
            model: provenance.model,
            reviewed_on: date(&provenance.reviewed_on).ok_or(ErrorKind::SetInvalid)?,
        },
        questions,
    };
    validate(&set)?;
    Ok(set)
}

fn validate(set: &SetFile) -> Result<(), ErrorKind> {
    if set.title.trim().is_empty()
        || set.document_title.trim().is_empty()
        || set.text.trim().is_empty()
        || set.questions.is_empty()
        || !(0..=9999).contains(&set.provenance.reviewed_on.year())
        || !unicode_normalization::is_nfc(&set.text)
    {
        return Err(ErrorKind::SetInvalid);
    }

    let paragraphs = paragraphs(&set.text);
    let mut ids = HashSet::new();
    let mut stems: Vec<HashSet<String>> = Vec::new();
    let mut stem_prefixes: HashMap<String, Vec<usize>> = HashMap::new();
    for question in &set.questions {
        if !ids.insert(question.id) {
            return Err(ErrorKind::SetInvalid);
        }
        check_with_paragraphs(&set.text, &paragraphs, &question.content)
            .map_err(|_| ErrorKind::SetInvalid)?;
        let stem = significant_words(&question.content.stem);
        let mut ordered: Vec<_> = stem.iter().collect();
        ordered.sort_unstable();
        // Jaccard ≥ 0,8 thì từ chung đầu tiên sẽ nằm trong
        // 1 + floor(len/5) từ đầu của cả hai tập đã sắp xếp.
        let prefix_len = 1 + ordered.len() / 5;
        let previous: HashSet<_> = ordered
            .iter()
            .take(prefix_len)
            .filter_map(|word| stem_prefixes.get(*word))
            .flatten()
            .copied()
            .collect();
        if previous
            .into_iter()
            .any(|i| similar_word_sets(&stems[i], &stem))
        {
            return Err(ErrorKind::SetInvalid);
        }
        for word in ordered.into_iter().take(prefix_len) {
            stem_prefixes
                .entry(word.clone())
                .or_default()
                .push(stems.len());
        }
        stems.push(stem);
    }
    Ok(())
}

fn checksum(text: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(text.as_bytes()) {
        hex.push(char::from(HEX[usize::from(byte >> 4)]));
        hex.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    hex
}

fn parse<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, ErrorKind> {
    serde_json::from_slice(bytes).map_err(|_| ErrorKind::SetInvalid)
}

fn uuid(s: &str) -> Result<Uuid, ErrorKind> {
    Uuid::parse_str(s).map_err(|_| ErrorKind::SetInvalid)
}

fn date(value: &str) -> Option<Date> {
    if value.len() != 10 {
        return None;
    }
    let (year, rest) = value.split_once('-')?;
    let (month, day) = rest.split_once('-')?;
    if year.len() != 4
        || month.len() != 2
        || day.len() != 2
        || ![year, month, day]
            .into_iter()
            .flat_map(str::bytes)
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    Date::from_calendar_date(
        year.parse().ok()?,
        month.parse::<u8>().ok()?.try_into().ok()?,
        day.parse().ok()?,
    )
    .ok()
}

fn size_error() -> ErrorKind {
    ErrorKind::FileTooLarge {
        max_bytes: MAX_BYTES,
    }
}

#[derive(Default)]
struct BoundedBuffer {
    data: Vec<u8>,
    too_large: bool,
}

impl Write for BoundedBuffer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.len() > MAX_BYTES as usize - self.data.len() {
            self.too_large = true;
            return Err(io::Error::other("readclue set exceeds its size limit"));
        }
        self.data.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: String,
    version: u32,
    set_id: String,
    title: String,
    document: Object<FileDocument>,
    provenance: Object<FileProvenance>,
    questions: Vec<Object<FileQuestion>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FileDocument {
    title: String,
    text: String,
    sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FileProvenance {
    ai_generated: bool,
    engine: Option<String>,
    model: Option<String>,
    human_review: HumanReview,
    reviewed_on: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum HumanReview {
    AllApproved,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FileQuestion {
    id: String,
    stem: String,
    options: Vec<Object<FileOption>>,
    correct: String,
    explanation: String,
    evidence: Vec<Object<FileEvidence>>,
    level: Level,
    kind: Kind,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FileOption {
    id: String,
    text: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FileEvidence {
    start: u32,
    end: u32,
    quote: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::{Candidate, Quote, check};
    use crate::testutil::{ids, q};
    use rc_contract::{Kind, Level, Span, Uuid};
    use serde_json::{Value, json};

    const TEXT: &str = "Bà Tư gánh rau ra chợ.\nBà mua cho cháu quyển vở mới.";

    fn sample() -> SetFile {
        let content = check(
            TEXT,
            &Candidate {
                stem: "Bà Tư mua gì?".into(),
                options: ["Cuốn tập", "Cái áo", "Đôi dép", "Chiếc nón"]
                    .map(String::from)
                    .to_vec(),
                correct_index: 0,
                level: Level::ThongHieu,
                kind: Kind::Inference,
                explanation: "Đoạn hai.".into(),
                evidence: vec![Quote {
                    paragraph: 1,
                    quote: "quyển vở mới".into(),
                }],
            },
            &[],
            ids(),
        )
        .unwrap();
        SetFile {
            set_id: SetId(Uuid::from_u128(7)),
            title: "Bộ thử".into(),
            document_title: "Gánh rau".into(),
            text: TEXT.into(),
            provenance: Provenance {
                ai_generated: true,
                engine: Some("claude_code".into()),
                model: None,
                reviewed_on: Date::from_calendar_date(2026, 12u8.try_into().unwrap(), 29).unwrap(),
            },
            questions: vec![SetQuestion { id: q(1), content }],
        }
    }

    fn file() -> Value {
        serde_json::from_slice(&write(&sample()).unwrap()).unwrap()
    }

    fn read_value(v: &Value) -> Result<SetFile, ErrorKind> {
        read(v.to_string().as_bytes())
    }

    #[test]
    fn write_then_read_is_unchanged() {
        assert_eq!(read(&write(&sample()).unwrap()), Ok(sample()));
    }

    #[test]
    fn file_has_the_design_fields() {
        let v = file();
        assert_eq!(v["format"], "readclue-set");
        assert_eq!(v["version"], 1);
        assert_eq!(v["provenance"]["human_review"], "all_approved");
        assert_eq!(v["provenance"]["reviewed_on"], "2026-12-29");
        assert_eq!(v["document"]["sha256"].as_str().unwrap().len(), 64);
        let e = &v["questions"][0]["evidence"][0];
        assert_eq!(e["quote"], "quyển vở mới");
        assert_eq!(v["questions"][0]["level"], "thong_hieu");
    }

    #[test]
    fn newer_version_is_named_even_with_unknown_fields() {
        let mut v = file();
        v["version"] = json!(2);
        v["moi"] = json!(true);
        assert_eq!(
            read_value(&v),
            Err(ErrorKind::SetVersionUnsupported { found: 2 })
        );
    }

    #[test]
    fn hand_edits_are_rejected() {
        let edits: &[(&str, Value)] = &[
            ("/format", json!("khac")),
            ("/version", json!(0)),
            ("/version", json!("1")),
            ("/set_id", json!("khong-phai-uuid")),
            ("/title", json!(" ")),
            ("/document/text", json!("Bài khác hẳn.")),
            ("/document/sha256", json!("00")),
            ("/provenance/human_review", json!("none")),
            ("/provenance/reviewed_on", json!("2026-02-30")),
            ("/provenance/reviewed_on", json!("hôm qua")),
            ("/questions", json!([])),
            ("/questions/0/id", json!("x")),
            ("/questions/0/stem", json!("")),
            ("/questions/0/options/1/text", json!("Cuốn tập")),
            (
                "/questions/0/correct",
                json!(Uuid::from_u128(5).to_string()),
            ),
            ("/questions/0/evidence/0/quote", json!("quyển vở cũ")),
            ("/questions/0/evidence/0/start", json!(1)),
            ("/questions/0/evidence/0/end", json!(4_000_000_000u32)),
            ("/questions/0/evidence/0/end", json!(-1)),
            ("/questions/0/evidence", json!([])),
            ("/questions/0/level", json!("kho")),
        ];
        for (path, value) in edits {
            let mut v = file();
            *v.pointer_mut(path).unwrap() = value.clone();
            assert_eq!(read_value(&v), Err(ErrorKind::SetInvalid), "{path} {value}");
        }
        let mut extra = file();
        extra["questions"][0]["them"] = json!(1);
        assert_eq!(read_value(&extra), Err(ErrorKind::SetInvalid));
        let mut twice = file();
        let first = twice["questions"][0].clone();
        twice["questions"].as_array_mut().unwrap().push(first);
        assert_eq!(read_value(&twice), Err(ErrorKind::SetInvalid));
    }

    #[test]
    fn decomposed_text_is_rejected_even_with_matching_hash() {
        let mut s = sample();
        s.text.push_str(" e\u{302}");
        assert_eq!(write(&s), Err(ErrorKind::SetInvalid));
    }

    #[test]
    fn write_refuses_what_read_would_refuse() {
        let mut s = sample();
        s.questions[0].content.evidence = vec![Span { start: 0, end: 999 }];
        assert_eq!(write(&s), Err(ErrorKind::SetInvalid));
    }

    #[test]
    fn oversized_file_is_refused_before_parsing() {
        let big = vec![b' '; MAX_BYTES as usize + 1];
        let limit = ErrorKind::FileTooLarge {
            max_bytes: MAX_BYTES,
        };
        assert_eq!(read(&big), Err(limit.clone()));
        let mut s = sample();
        s.title = "a".repeat(MAX_BYTES as usize);
        assert_eq!(write(&s), Err(limit));
    }

    #[test]
    fn damaged_bytes_never_panic() {
        let good = write(&sample()).unwrap();
        for end in 0..good.len() {
            let _ = read(&good[..end]);
        }
        for i in 0..good.len() {
            for b in [0, b'"', b'9', b'}', 0xff] {
                let mut bad = good.clone();
                bad[i] = b;
                let _ = read(&bad);
            }
        }
        let deep = "[".repeat(100_000);
        assert_eq!(read(deep.as_bytes()), Err(ErrorKind::SetInvalid));
    }
}

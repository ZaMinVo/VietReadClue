//! Khuôn JSON của đầu ra mô hình (design.md mục 3). Thừa hay thiếu trường đều bị loại.

use rc_contract::DropReason;
use serde::Deserialize;
use serde_json::value::RawValue;

use super::{Candidate, Quote};
use crate::wire::{Kind, Level, Object};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply<'a> {
    #[serde(borrow)]
    questions: Vec<&'a RawValue>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelQuestion {
    stem: String,
    options: Vec<String>,
    correct_index: usize,
    level: Level,
    kind: Kind,
    explanation: String,
    evidence: Vec<Object<ModelQuote>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelQuote {
    paragraph: usize,
    quote: String,
}

/// Lỗi ngoài cùng: cả lời đáp bị loại. Lỗi trong một câu: chỉ câu đó bị loại.
pub fn parse_candidates(json: &str) -> Result<Vec<Result<Candidate, DropReason>>, DropReason> {
    let Object(reply): Object<Reply<'_>> =
        serde_json::from_str(json).map_err(|_| DropReason::BadShape)?;
    Ok(reply
        .questions
        .into_iter()
        .map(|raw| {
            let Object(q): Object<ModelQuestion> =
                serde_json::from_str(raw.get()).map_err(|_| DropReason::BadShape)?;
            Ok(Candidate {
                stem: q.stem,
                options: q.options,
                correct_index: q.correct_index,
                level: q.level.into(),
                kind: q.kind.into(),
                explanation: q.explanation,
                evidence: q
                    .evidence
                    .into_iter()
                    .map(|Object(e)| Quote {
                        paragraph: e.paragraph,
                        quote: e.quote,
                    })
                    .collect(),
            })
        })
        .collect())
}

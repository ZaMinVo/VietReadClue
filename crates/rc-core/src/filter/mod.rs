//! Luật chắc chắn cho câu hỏi của mô hình, và tìm vị trí căn cứ.

mod shape;
#[cfg(test)]
mod tests;

use std::{collections::HashSet, sync::LazyLock};

use rc_contract::{DropReason, Kind, Level, OptionId, OptionView, QuestionContent, Span, Uuid};

use crate::text::{nfc, paragraphs, words};

static STOP_WORDS: LazyLock<HashSet<&str>> =
    LazyLock::new(|| include_str!("../../data/stop-words.txt").lines().collect());
static UNSUITABLE_PHRASES: LazyLock<Vec<Vec<String>>> = LazyLock::new(|| {
    include_str!("../../data/unsuitable-phrases.txt")
        .lines()
        .map(words)
        .collect()
});

pub use shape::parse_candidates;

/// Câu đúng như mô hình trả, chưa được tin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub stem: String,
    pub options: Vec<String>,
    pub correct_index: usize,
    pub level: Level,
    pub kind: Kind,
    pub explanation: String,
    pub evidence: Vec<Quote>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    pub paragraph: usize,
    pub quote: String,
}

/// Kết quả hai lần mô hình làm lại câu hỏi. `None`: không trả lời được, tính là lệch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Verdict {
    /// Đáp án khi có cả bài.
    pub with_passage: Option<usize>,
    /// Đáp án khi chỉ có căn cứ.
    pub with_evidence: Option<usize>,
    pub unsuitable: bool,
}

/// Vị trí byte của trích dẫn trong `text` (đã NFC). Phải thấy đúng một lần trong đoạn đó.
pub fn locate(text: &str, paragraph: usize, quote: &str) -> Option<Span> {
    let span = *paragraphs(text).get(paragraph)?;
    locate_in_paragraph(text, span, &nfc(quote))
}

fn locate_in_paragraph(text: &str, paragraph: Span, quote: &str) -> Option<Span> {
    let line = slice(text, paragraph)?;
    let first_char = quote.chars().next()?;
    if quote.trim().is_empty() {
        return None;
    }
    let first = line.find(quote)?;
    // Tìm từ ký tự kế tiếp để bắt cả hai lần khớp chồng lên nhau.
    if line[first + first_char.len_utf8()..].contains(quote) {
        return None;
    }
    let start = paragraph.start as usize + first;
    Some(Span {
        start: u32::try_from(start).ok()?,
        end: u32::try_from(start + quote.len()).ok()?,
    })
}

pub(crate) fn slice(text: &str, span: Span) -> Option<&str> {
    text.get(span.start as usize..span.end as usize)
}

/// Luật áp cho một câu đã có vị trí căn cứ. Dùng cả khi người lớn sửa câu và khi nhập file.
pub fn check_content(text: &str, c: &QuestionContent) -> Result<(), DropReason> {
    check_with_paragraphs(text, &paragraphs(text), c)
}

pub(crate) fn check_with_paragraphs(
    text: &str,
    paragraphs: &[Span],
    c: &QuestionContent,
) -> Result<(), DropReason> {
    let option_text = c.options.iter().map(|option| option.text.as_str());
    if !has_shape(&c.stem, &c.explanation, option_text, c.evidence.len())
        || c.options
            .iter()
            .map(|option| option.id)
            .collect::<HashSet<_>>()
            .len()
            != 4
    {
        return Err(DropReason::BadShape);
    }
    let correct = correct_index(c).ok_or(DropReason::BadShape)?;
    for &span in &c.evidence {
        let paragraph = paragraphs
            .partition_point(|paragraph| paragraph.start <= span.start)
            .checked_sub(1)
            .map(|i| paragraphs[i]);
        let quote = slice(text, span).ok_or(DropReason::EvidenceNotFound)?;
        if paragraph.and_then(|p| locate_in_paragraph(text, p, quote)) != Some(span) {
            return Err(DropReason::EvidenceNotFound);
        }
    }

    let options: Vec<_> = c.options.iter().map(|option| words(&option.text)).collect();
    if options.iter().collect::<HashSet<_>>().len() != 4 {
        return Err(DropReason::DuplicateOptions);
    }
    let stem = words(&c.stem);
    if stem
        .iter()
        .filter(|word| !STOP_WORDS.contains(word.as_str()))
        .any(|word| {
            options[correct].contains(word)
                && options
                    .iter()
                    .enumerate()
                    .all(|(i, answer)| i == correct || !answer.contains(word))
        })
    {
        return Err(DropReason::WordOverlap);
    }
    let explanation = words(&c.explanation);
    if options.iter().chain([&stem, &explanation]).any(|tokens| {
        UNSUITABLE_PHRASES
            .iter()
            .any(|phrase| tokens.windows(phrase.len()).any(|w| w == phrase))
    }) {
        return Err(DropReason::Unsuitable);
    }
    Ok(())
}

fn has_shape<'a>(
    stem: &str,
    explanation: &str,
    mut options: impl ExactSizeIterator<Item = &'a str>,
    evidence_count: usize,
) -> bool {
    !stem.trim().is_empty()
        && !explanation.trim().is_empty()
        && options.len() == 4
        && options.all(|option| !option.trim().is_empty())
        && (1..=3).contains(&evidence_count)
}

fn correct_index(content: &QuestionContent) -> Option<usize> {
    content
        .options
        .iter()
        .position(|option| option.id == content.correct)
}

/// Hai câu hỏi có gần như cùng tập từ (bỏ từ dừng).
pub fn same_question(a: &str, b: &str) -> bool {
    let a = significant_words(a);
    let b = significant_words(b);
    if a.is_empty() && b.is_empty() {
        return false;
    }
    similar_word_sets(&a, &b)
}

pub(crate) fn significant_words(stem: &str) -> HashSet<String> {
    let tokens = words(stem);
    let important: HashSet<_> = tokens
        .iter()
        .filter(|word| !STOP_WORDS.contains(word.as_str()))
        .cloned()
        .collect();
    if important.is_empty() {
        return tokens.into_iter().collect();
    }
    important
}

pub(crate) fn similar_word_sets(a: &HashSet<String>, b: &HashSet<String>) -> bool {
    // Jaccard ≥ 0,8. So sánh số nguyên để tránh sai số ở ngưỡng.
    let shared = a.intersection(b).count();
    shared * 5 >= (a.len() + b.len() - shared) * 4
}

/// Biến câu của mô hình thành câu của app, hoặc nói vì sao loại. `kept` là câu đã giữ.
pub fn check(
    text: &str,
    candidate: &Candidate,
    kept: &[QuestionContent],
    mut new_id: impl FnMut() -> Uuid,
) -> Result<QuestionContent, DropReason> {
    if candidate.correct_index >= candidate.options.len()
        || !has_shape(
            &candidate.stem,
            &candidate.explanation,
            candidate.options.iter().map(String::as_str),
            candidate.evidence.len(),
        )
    {
        return Err(DropReason::BadShape);
    }
    let paragraphs = paragraphs(text);
    let evidence = candidate
        .evidence
        .iter()
        .map(|e| {
            paragraphs
                .get(e.paragraph)
                .and_then(|&span| locate_in_paragraph(text, span, &nfc(&e.quote)))
                .ok_or(DropReason::EvidenceNotFound)
        })
        .collect::<Result<Vec<_>, _>>()?;

    let options: Vec<_> = candidate
        .options
        .iter()
        .map(|option| OptionView {
            id: OptionId(new_id()),
            text: nfc(option),
        })
        .collect();
    let content = QuestionContent {
        stem: nfc(&candidate.stem),
        correct: options[candidate.correct_index].id,
        options,
        explanation: nfc(&candidate.explanation),
        evidence,
        level: candidate.level,
        kind: candidate.kind,
    };
    check_with_paragraphs(text, &paragraphs, &content)?;
    if kept
        .iter()
        .any(|previous| same_question(&previous.stem, &content.stem))
    {
        return Err(DropReason::DuplicateQuestion);
    }
    Ok(content)
}

/// Áp kết quả làm lại. `correct_index` theo thứ tự phương án của `content`.
pub fn judge(content: &QuestionContent, verdict: Verdict) -> Result<(), DropReason> {
    if verdict.unsuitable {
        return Err(DropReason::Unsuitable);
    }
    let correct = correct_index(content).ok_or(DropReason::BadShape)?;
    if verdict.with_passage != Some(correct) {
        return Err(DropReason::SolverDisagrees);
    }
    if verdict.with_evidence != Some(correct) {
        return Err(DropReason::EvidenceInsufficient);
    }
    Ok(())
}

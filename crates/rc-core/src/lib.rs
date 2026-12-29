//! Bộ lọc, đổi mức, lịch ôn, thống kê, định dạng file. Hàm thuần.
//!
//! Không đọc đồng hồ, file hay số ngẫu nhiên: ngày, byte và ID do nơi gọi đưa vào.

pub mod filter;
pub mod level;
pub mod schedule;
pub mod setfile;
pub mod stats;
pub mod text;
mod wire;

use rc_contract::{Kind, Level, QuestionId, SessionKind};

/// Một câu trả lời đã lưu. Mọi hàm nhận lịch sử **theo đúng thứ tự trả lời**.
/// Lần đầu của một câu là phần tử đầu tiên mang ID đó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attempt {
    pub question: QuestionId,
    pub level: Level,
    pub kind: Kind,
    pub session: SessionKind,
    pub correct: bool,
}

fn first_tries(history: &[Attempt]) -> impl Iterator<Item = &Attempt> {
    let mut seen = std::collections::HashSet::new();
    history.iter().filter(move |a| seen.insert(a.question))
}

#[cfg(test)]
mod testutil {
    use super::*;
    use rc_contract::Uuid;

    pub fn q(n: u128) -> QuestionId {
        QuestionId(Uuid::from_u128(n))
    }

    pub fn attempt(n: u128, level: Level, correct: bool) -> Attempt {
        Attempt {
            question: q(n),
            level,
            kind: Kind::Detail,
            session: SessionKind::Practice,
            correct,
        }
    }

    pub fn ids() -> impl FnMut() -> Uuid {
        let mut n = 1000u128;
        move || {
            n += 1;
            Uuid::from_u128(n)
        }
    }
}

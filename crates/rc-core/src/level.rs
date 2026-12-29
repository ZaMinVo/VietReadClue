//! Đổi mức và chọn câu cho một lượt.

use std::collections::HashSet;

use rc_contract::{Level, QuestionId, SessionKind};

use crate::{Attempt, first_tries};

pub const WINDOW: usize = 5;
pub const SESSION_SIZE: usize = 5;

/// Tính lại từ lịch sử. Chỉ tính lần trả lời đầu, ở lượt luyện, đúng mức đang đứng.
pub fn current_level(history: &[Attempt]) -> Level {
    let mut level = Level::NhanBiet;
    let mut window = std::collections::VecDeque::with_capacity(WINDOW);
    for answer in first_tries(history).filter(|answer| answer.session == SessionKind::Practice) {
        if answer.level != level {
            continue;
        }
        if window.len() == WINDOW {
            window.pop_front();
        }
        window.push_back(answer.correct);
        if window.len() < WINDOW {
            continue;
        }
        let correct = window.iter().filter(|&&answer| answer).count();
        let next = match (level, correct) {
            (Level::NhanBiet, 4..) => Level::ThongHieu,
            (Level::ThongHieu, 4..) => Level::VanDung,
            (Level::VanDung, 0..=2) => Level::ThongHieu,
            (Level::ThongHieu, 0..=2) => Level::NhanBiet,
            _ => level,
        };
        if next != level {
            level = next;
            window.clear();
        }
    }
    level
}

/// Tối đa `SESSION_SIZE` câu: ưu tiên mức hiện tại, thiếu thì mức gần nhất, rồi theo thứ tự trong bộ. Câu đã bị báo sai không được hỏi lại.
pub fn select(
    set: &[(QuestionId, Level)],
    level: Level,
    reported: &HashSet<QuestionId>,
) -> Vec<QuestionId> {
    let mut available: Vec<_> = set
        .iter()
        .filter(|(id, _)| !reported.contains(id))
        .collect();
    available.sort_by_key(|(_, candidate)| (*candidate as u8).abs_diff(level as u8));
    available
        .into_iter()
        .take(SESSION_SIZE)
        .map(|(id, _)| *id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{attempt, q};
    use Level::{NhanBiet as N, ThongHieu as T, VanDung as V};

    /// Mỗi chuỗi "1101…" là các câu mới ở một mức, 1 là đúng.
    fn history(parts: &[(Level, &str)]) -> Vec<Attempt> {
        let mut n = 0;
        parts
            .iter()
            .flat_map(|(l, s)| s.chars().map(move |c| (*l, c == '1')))
            .map(|(l, c)| {
                n += 1;
                attempt(n, l, c)
            })
            .collect()
    }

    #[test]
    fn starts_at_nhan_biet() {
        assert_eq!(current_level(&[]), N);
    }

    #[test]
    fn four_of_five_goes_up() {
        assert_eq!(current_level(&history(&[(N, "11110")])), T);
    }

    #[test]
    fn four_answers_are_not_enough() {
        assert_eq!(current_level(&history(&[(N, "1111")])), N);
    }

    #[test]
    fn three_of_five_stays_then_window_slides() {
        assert_eq!(current_level(&history(&[(N, "01101")])), N);
        // 5 câu gần nhất là 11011.
        assert_eq!(current_level(&history(&[(N, "011011")])), T);
    }

    #[test]
    fn under_half_goes_down_and_stops_at_the_bottom() {
        assert_eq!(current_level(&history(&[(N, "11111"), (T, "11000")])), N);
        assert_eq!(current_level(&history(&[(N, "00000")])), N);
    }

    #[test]
    fn count_restarts_after_a_change() {
        assert_eq!(current_level(&history(&[(N, "11111"), (T, "1111")])), T);
        assert_eq!(current_level(&history(&[(N, "11111"), (T, "11110")])), V);
        assert_eq!(
            current_level(&history(&[(N, "11111"), (T, "11111"), (V, "11111")])),
            V
        );
    }

    #[test]
    fn other_levels_reviews_and_repeats_do_not_count() {
        let mut h = history(&[(N, "1111")]);
        h.push(attempt(90, V, true));
        h.push(attempt(1, N, true));
        h.push(Attempt {
            session: SessionKind::Review,
            ..attempt(91, N, true)
        });
        assert_eq!(current_level(&h), N);
    }

    #[test]
    fn same_history_same_level() {
        let h = history(&[(N, "11110"), (T, "00110"), (N, "101")]);
        assert_eq!(current_level(&h), current_level(&h.clone()));
    }

    #[test]
    fn select_prefers_current_level_in_set_order() {
        let set = [(q(1), N), (q(2), T), (q(3), T), (q(4), V), (q(5), T)];
        assert_eq!(
            select(&set, T, &HashSet::new()),
            [q(2), q(3), q(5), q(1), q(4)]
        );
    }

    #[test]
    fn select_uses_nearest_level_when_missing() {
        let set = [(q(1), N), (q(2), T)];
        assert_eq!(select(&set, V, &HashSet::new()), [q(2), q(1)]);
    }

    #[test]
    fn select_caps_at_five_and_skips_reported() {
        let set: Vec<_> = (1..=9).map(|i| (q(i), N)).collect();
        let reported = HashSet::from([q(2)]);
        assert_eq!(select(&set, N, &reported), [q(1), q(3), q(4), q(5), q(6)]);
    }
}

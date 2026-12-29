//! Lịch ôn câu sai (1, 3, 7 ngày) và thứ tự phương án khi hỏi lại.

use rc_contract::Date;

/// `step` từ 1 đến 3, ứng với khoảng chờ 1, 3, 7 ngày.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReviewState {
    pub step: u8,
    pub due_on: Date,
}

/// Trạng thái sau một câu trả lời ngày `today`. `None`: không nằm trong danh sách ôn.
/// Trả lời đúng trước hạn không được tính là một lần ôn.
pub fn after_answer(state: Option<ReviewState>, correct: bool, today: Date) -> Option<ReviewState> {
    let step = if correct {
        let state = state?;
        if !is_due(state, today) {
            return Some(state);
        }
        match state.step {
            1 => 2,
            2 => 3,
            _ => return None,
        }
    } else {
        1
    };
    let days = [1, 3, 7][usize::from(step - 1)];
    let due_on = (0..days).fold(today, |day, _| day.next_day().unwrap_or(day));
    Some(ReviewState { step, due_on })
}

/// Quá hạn vẫn chờ, giữ nguyên bước.
pub fn is_due(state: ReviewState, today: Date) -> bool {
    state.due_on <= today
}

/// Thứ tự hiện của phương án khi câu đã được trả lời `times_answered` lần: xoay vòng,
/// nên luôn khác lần trước mà không cần lưu thêm gì.
pub fn option_order<T: Clone>(options: &[T], times_answered: u32) -> Vec<T> {
    if options.is_empty() {
        return Vec::new();
    }
    let offset = times_answered as usize % options.len();
    let (before, after) = options.split_at(offset);
    after.iter().chain(before).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ngày thứ `n` của bài thử, qua cả ranh giới năm.
    fn day(n: u32) -> Date {
        let mut d = Date::from_ordinal_date(2026, 360).unwrap();
        for _ in 1..n {
            d = d.next_day().unwrap();
        }
        d
    }

    fn st(step: u8, n: u32) -> Option<ReviewState> {
        Some(ReviewState {
            step,
            due_on: day(n),
        })
    }

    #[test]
    fn correct_new_question_is_not_listed() {
        assert_eq!(after_answer(None, true, day(1)), None);
    }

    #[test]
    fn three_correct_reviews_leave_the_list() {
        let a = after_answer(None, false, day(1));
        assert_eq!(a, st(1, 2));
        let b = after_answer(a, true, day(2));
        assert_eq!(b, st(2, 5));
        let c = after_answer(b, true, day(5));
        assert_eq!(c, st(3, 12));
        assert_eq!(after_answer(c, true, day(12)), None);
    }

    #[test]
    fn wrong_at_any_step_returns_to_first() {
        assert_eq!(after_answer(st(2, 5), false, day(5)), st(1, 6));
        assert_eq!(after_answer(st(3, 12), false, day(20)), st(1, 21));
    }

    #[test]
    fn late_review_keeps_step_and_counts_from_answer_day() {
        let s = st(2, 5).unwrap();
        assert!(is_due(s, day(15)));
        assert_eq!(after_answer(Some(s), true, day(15)), st(3, 22));
    }

    #[test]
    fn early_correct_answer_changes_nothing() {
        assert!(!is_due(st(2, 5).unwrap(), day(4)));
        assert_eq!(after_answer(st(2, 5), true, day(4)), st(2, 5));
    }

    #[test]
    fn option_order_differs_from_previous_and_keeps_items() {
        let o = ['a', 'b', 'c', 'd'];
        assert_eq!(option_order(&o, 0), o);
        for n in 1..12 {
            let now = option_order(&o, n);
            assert_ne!(now, option_order(&o, n - 1));
            let mut sorted = now.clone();
            sorted.sort_unstable();
            assert_eq!(sorted, o);
        }
        assert!(option_order::<char>(&[], 3).is_empty());
    }
}

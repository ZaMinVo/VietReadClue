//! Tỉ lệ đúng theo mức và loại câu, chỉ tính lần trả lời đầu.

use rc_contract::{Analytics, Kind, Level, Rate};

use crate::{Attempt, first_tries};

pub const MIN_ANSWERS: u32 = 10;

pub fn analytics(history: &[Attempt], due_reviews: u32) -> Analytics {
    let levels = [Level::NhanBiet, Level::ThongHieu, Level::VanDung];
    let kinds = [
        Kind::MainIdea,
        Kind::Detail,
        Kind::Inference,
        Kind::Vocabulary,
    ];
    let mut level_totals = [(0, 0); 3];
    let mut kind_totals = [(0, 0); 4];
    let mut answered = 0;
    for answer in first_tries(history) {
        answered += 1;
        for (total, correct) in [
            &mut level_totals[answer.level as usize],
            &mut kind_totals[answer.kind as usize],
        ] {
            *total += 1;
            *correct += u32::from(answer.correct);
        }
    }
    Analytics {
        answered,
        by_level: levels.into_iter().zip(level_totals.map(rate)).collect(),
        by_kind: kinds.into_iter().zip(kind_totals.map(rate)).collect(),
        due_reviews,
    }
}

fn rate((answered, correct): (u32, u32)) -> Rate {
    if answered < MIN_ANSWERS {
        Rate::NotEnough { answered }
    } else {
        Rate::Percent { correct, answered }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::attempt;
    use rc_contract::SessionKind;

    fn of(kind: Kind, count: u128, correct: u128) -> Vec<Attempt> {
        (0..count)
            .map(|i| Attempt {
                kind,
                ..attempt((kind as u128) * 100 + i, Level::NhanBiet, i < correct)
            })
            .collect()
    }

    fn rate(a: &Analytics, k: Kind) -> Rate {
        a.by_kind.iter().find(|(x, _)| *x == k).unwrap().1
    }

    #[test]
    fn nine_is_not_enough_ten_is() {
        let mut h = of(Kind::Inference, 9, 9);
        h.extend(of(Kind::Detail, 10, 7));
        let a = analytics(&h, 2);
        assert_eq!(rate(&a, Kind::Inference), Rate::NotEnough { answered: 9 });
        assert_eq!(
            rate(&a, Kind::Detail),
            Rate::Percent {
                correct: 7,
                answered: 10
            }
        );
        assert_eq!(rate(&a, Kind::Vocabulary), Rate::NotEnough { answered: 0 });
        assert_eq!((a.answered, a.due_reviews), (19, 2));
        assert_eq!((a.by_level.len(), a.by_kind.len()), (3, 4));
        assert_eq!(
            a.by_level[0],
            (
                Level::NhanBiet,
                Rate::Percent {
                    correct: 16,
                    answered: 19
                }
            )
        );
    }

    #[test]
    fn reviews_do_not_change_rates() {
        let mut h = of(Kind::Detail, 10, 7);
        let before = analytics(&h, 0);
        h.push(Attempt {
            session: SessionKind::Review,
            correct: true,
            ..h[9]
        });
        assert_eq!(analytics(&h, 0), before);
    }
}

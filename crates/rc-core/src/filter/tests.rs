use rc_contract::{DropReason, Kind, Level, OptionId, Uuid};
use unicode_normalization::UnicodeNormalization;

use super::*;
use crate::testutil::ids;

const TEXT: &str = "Sáng sớm, bà Tư gánh hai thúng rau ra chợ. Rau còn đọng sương.\n\n\
                    Đến trưa, gánh rau đã vơi. Bà mua cho cháu quyển vở mới. Rau bán hết.";

fn good() -> Candidate {
    Candidate {
        stem: "Bà Tư mua gì cho cháu?".into(),
        options: ["Một cuốn tập", "Một cái áo", "Một đôi dép", "Một chiếc nón"]
            .map(String::from)
            .to_vec(),
        correct_index: 0,
        level: Level::NhanBiet,
        kind: Kind::Detail,
        explanation: "Đoạn hai nói bà mua quyển vở.".into(),
        evidence: vec![Quote {
            paragraph: 1,
            quote: "quyển vở mới".into(),
        }],
    }
}

fn run(c: &Candidate) -> Result<QuestionContent, DropReason> {
    check(TEXT, c, &[], ids())
}

fn quoted(paragraph: usize, quote: &str) -> Candidate {
    Candidate {
        evidence: vec![Quote {
            paragraph,
            quote: quote.into(),
        }],
        ..good()
    }
}

fn cut(s: Span) -> &'static str {
    &TEXT[s.start as usize..s.end as usize]
}

#[test]
fn keeps_a_good_question_with_byte_span() {
    let got = run(&good()).unwrap();
    assert_eq!(cut(got.evidence[0]), "quyển vở mới");
    assert_eq!(got.options.len(), 4);
    assert_eq!(got.correct, got.options[0].id);
    check_content(TEXT, &got).unwrap();
}

#[test]
fn nfd_quote_and_options_from_the_model_are_stored_as_nfc() {
    let mut c = quoted(1, &"quyển vở mới".nfd().collect::<String>());
    c.stem = c.stem.nfd().collect();
    c.options = c.options.iter().map(|o| o.nfd().collect()).collect();
    let got = run(&c).unwrap();
    assert_eq!(cut(got.evidence[0]), "quyển vở mới");
    assert_eq!(got.stem, good().stem);
    assert_eq!(got.options[1].text, "Một cái áo");
}

#[test]
fn evidence_not_found() {
    for c in [
        quoted(1, "quyển vở cũ"),  // diễn đạt lại
        quoted(0, "quyển vở mới"), // sai đoạn
        quoted(9, "quyển vở mới"), // không có đoạn
        quoted(1, "   "),          // rỗng
    ] {
        assert_eq!(
            run(&c),
            Err(DropReason::EvidenceNotFound),
            "{:?}",
            c.evidence
        );
    }
}

#[test]
fn evidence_seen_twice_in_the_paragraph_is_rejected() {
    assert_eq!(locate("la la la", 0, "la la"), None);
    assert_eq!(locate("Rau và Rau", 0, "Rau"), None);
    // Cùng chữ ở đoạn khác không làm câu bị loại.
    assert!(
        locate(
            "Rau
Rau", 1, "Rau"
        )
        .is_some()
    );
}

#[test]
fn duplicate_options() {
    let mut c = good();
    c.options[2] = "  một CÁI áo. ".into();
    assert_eq!(run(&c), Err(DropReason::DuplicateOptions));
}

#[test]
fn word_overlap_only_when_no_wrong_option_shares_the_word() {
    let mut c = good();
    c.options[0] = "Quà cho cháu".into();
    assert_eq!(run(&c), Err(DropReason::WordOverlap));
    c.options[1] = "Áo của cháu".into();
    assert!(run(&c).is_ok());
}

#[test]
fn duplicate_question() {
    let kept = vec![run(&good()).unwrap()];
    let mut again = good();
    again.stem = "Bà Tư đã mua gì cho cháu vậy?".into();
    assert_eq!(
        check(TEXT, &again, &kept, ids()),
        Err(DropReason::DuplicateQuestion)
    );
    again.stem = "Bà Tư gánh gì ra chợ?".into();
    assert!(check(TEXT, &again, &kept, ids()).is_ok());
}

#[test]
fn unsuitable_words_and_flag() {
    let mut c = good();
    c.explanation = "Xem phim khiêu dâm.".into();
    assert_eq!(run(&c), Err(DropReason::Unsuitable));
    let kept = run(&good()).unwrap();
    let flagged = Verdict {
        with_passage: Some(0),
        with_evidence: Some(0),
        unsuitable: true,
    };
    assert_eq!(judge(&kept, flagged), Err(DropReason::Unsuitable));
}

#[test]
fn solver_disagrees_and_evidence_insufficient() {
    let kept = run(&good()).unwrap();
    let v = |a, b| Verdict {
        with_passage: a,
        with_evidence: b,
        unsuitable: false,
    };
    assert_eq!(judge(&kept, v(Some(0), Some(0))), Ok(()));
    assert_eq!(
        judge(&kept, v(Some(1), Some(0))),
        Err(DropReason::SolverDisagrees)
    );
    assert_eq!(
        judge(&kept, v(None, Some(0))),
        Err(DropReason::SolverDisagrees)
    );
    assert_eq!(
        judge(&kept, v(Some(0), Some(3))),
        Err(DropReason::EvidenceInsufficient)
    );
    assert_eq!(
        judge(&kept, v(Some(0), None)),
        Err(DropReason::EvidenceInsufficient)
    );
}

#[test]
fn bad_shape_of_a_candidate() {
    let changes: [fn(&mut Candidate); 7] = [
        |c| c.options.truncate(3),
        |c| c.correct_index = 4,
        |c| c.stem = " ".into(),
        |c| c.options[3] = String::new(),
        |c| c.explanation.clear(),
        |c| c.evidence.clear(),
        |c| c.evidence = vec![c.evidence[0].clone(); 4],
    ];
    for change in changes {
        let mut c = good();
        change(&mut c);
        assert_eq!(run(&c), Err(DropReason::BadShape), "{c:?}");
    }
}

#[test]
fn check_content_rejects_broken_spans_and_answers() {
    let kept = run(&good()).unwrap();
    for (start, end) in [(0, 0), (5, 2), (2, 9), (0, u32::MAX)] {
        let mut c = kept.clone();
        c.evidence = vec![Span { start, end }];
        assert_eq!(check_content(TEXT, &c), Err(DropReason::EvidenceNotFound));
    }
    let mut c = kept.clone();
    c.correct = OptionId(Uuid::from_u128(1));
    assert_eq!(check_content(TEXT, &c), Err(DropReason::BadShape));
    let mut c = kept;
    c.options[1].id = c.options[0].id;
    assert_eq!(check_content(TEXT, &c), Err(DropReason::BadShape));
}

const ONE: &str = r#"{"stem":"s","options":["a","b","c","d"],"correct_index":1,"level":"van_dung",
"kind":"main_idea","explanation":"e","evidence":[{"paragraph":0,"quote":"q"}]}"#;

#[test]
fn parses_the_design_shape() {
    let got = parse_candidates(&format!(r#"{{"questions":[{ONE}]}}"#)).unwrap();
    let c = got[0].clone().unwrap();
    assert_eq!(
        (c.level, c.kind, c.correct_index),
        (Level::VanDung, Kind::MainIdea, 1)
    );
    assert_eq!(c.evidence[0].quote, "q");
}

#[test]
fn bad_shape_of_the_reply() {
    for bad in [
        "",
        "x",
        "[]",
        "{}",
        r#"{"questions":{}}"#,
        r#"{"questions":[],"x":1}"#,
    ] {
        assert_eq!(parse_candidates(bad), Err(DropReason::BadShape), "{bad}");
    }
    let extra = ONE.replacen('{', r#"{"x":1,"#, 1);
    let missing = ONE.replace(r#""explanation":"e","#, "");
    let level = ONE.replace("van_dung", "kho");
    let negative = ONE.replace(r#""correct_index":1"#, r#""correct_index":-1"#);
    let json = format!(r#"{{"questions":[{extra},{missing},{level},{negative},{ONE}]}}"#);
    let got = parse_candidates(&json).unwrap();
    assert!(got[..4].iter().all(|r| *r == Err(DropReason::BadShape)));
    assert!(got[4].is_ok());
}

#[test]
fn json_rejects_duplicate_members_and_array_objects() {
    let duplicate = ONE.replacen('{', r#"{"stem":"duplicate","#, 1);
    let array_evidence = ONE.replace(r#"{"paragraph":0,"quote":"q"}"#, r#"[0,"q"]"#);
    let reply = format!(r#"{{"questions":[{duplicate},{array_evidence},{ONE}]}}"#);
    let got = parse_candidates(&reply).unwrap();
    assert_eq!(got[0], Err(DropReason::BadShape));
    assert_eq!(got[1], Err(DropReason::BadShape));
    assert!(got[2].is_ok());
    assert_eq!(parse_candidates("[[]]"), Err(DropReason::BadShape));
}

#[test]
fn content_rejects_evidence_that_is_ambiguous_in_its_paragraph() {
    let mut content = run(&good()).unwrap();
    content.evidence = vec![Span { start: 0, end: 3 }];
    assert_eq!(
        check_content("Rau còn đọng sương. Rau mới hái.", &content),
        Err(DropReason::EvidenceNotFound)
    );
}

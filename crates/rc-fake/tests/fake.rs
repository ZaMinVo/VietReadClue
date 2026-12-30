//! Hành vi mà giao diện dựa vào khi phát triển với bản giả.

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use rc_contract::*;
use rc_fake::{Fake, Scenario, all_error_kinds};

const ENGINE: EngineId = EngineId::ClaudeCode;

fn run(fake: &Fake, cmd: Command) -> Result<Reply, ErrorKind> {
    let job = fake.submit(cmd);
    match terminal(&fake.drain_events(), job) {
        EventBody::Done(r) => Ok(r),
        EventBody::Failed(e) => Err(e.kind),
        other => panic!("unexpected {other:?}"),
    }
}

/// Đúng một sự kiện kết thúc, và nó là sự kiện cuối của job.
fn terminal(events: &[Event], job: JobId) -> EventBody {
    let mine: Vec<_> = events.iter().filter(|e| e.job == job).collect();
    let ends = mine
        .iter()
        .filter(|e| !matches!(e.body, EventBody::Progress(_)))
        .count();
    assert_eq!(ends, 1, "{mine:?}");
    let last = mine.last().unwrap().body.clone();
    assert!(!matches!(last, EventBody::Progress(_)), "{mine:?}");
    last
}

fn bundled_doc(fake: &Fake) -> DocumentId {
    let Ok(Reply::Documents(d)) = run(fake, Command::ListDocuments) else {
        panic!()
    };
    d[0].id
}

fn adult_with_consent(fake: &Fake) {
    run(
        fake,
        Command::EnterAdultArea {
            attested_18_plus: true,
        },
    )
    .unwrap();
    run(
        fake,
        Command::RecordConsent {
            engine: ENGINE,
            notice_version: 1,
        },
    )
    .unwrap();
}

fn generate(document: DocumentId) -> Command {
    Command::GenerateQuiz {
        document,
        engine: ENGINE,
        level: Level::NhanBiet,
    }
}

fn sets(fake: &Fake) -> Vec<SetSummary> {
    let Ok(Reply::Sets(s)) = run(fake, Command::ListSets) else {
        panic!()
    };
    s
}

/// Gom sự kiện cho tới khi job kết thúc.
fn wait(fake: &Fake, job: JobId) -> Vec<Event> {
    let start = Instant::now();
    let mut all = Vec::new();
    while !all
        .iter()
        .any(|e: &Event| e.job == job && !matches!(e.body, EventBody::Progress(_)))
    {
        assert!(start.elapsed() < Duration::from_secs(5), "job did not end");
        std::thread::sleep(Duration::from_millis(5));
        all.extend(fake.drain_events());
    }
    all
}

#[test]
fn generate_reports_progress_then_one_done_in_seq_order() {
    let fake = Fake::new();
    adult_with_consent(&fake);
    let doc = bundled_doc(&fake);
    let job = fake.submit(generate(doc));
    let events = fake.drain_events();
    assert!(events.len() > 1);
    assert!(events.windows(2).all(|w| w[0].seq < w[1].seq));
    let EventBody::Done(Reply::Generated(g)) = terminal(&events, job) else {
        panic!("{events:?}")
    };
    assert_eq!(g.kept, 5);
    assert!(
        sets(&fake)
            .iter()
            .any(|s| s.id == g.set && s.origin == SetOrigin::AiDraft)
    );
}

#[test]
fn adult_area_and_consent_are_required() {
    let fake = Fake::new();
    let doc = bundled_doc(&fake);
    assert_eq!(run(&fake, generate(doc)), Err(ErrorKind::AdultRequired));
    assert_eq!(
        run(&fake, Command::ListEngines),
        Err(ErrorKind::AdultRequired)
    );
    assert_eq!(
        run(
            &fake,
            Command::EnterAdultArea {
                attested_18_plus: false
            }
        ),
        Err(ErrorKind::AdultRequired)
    );
    run(
        &fake,
        Command::EnterAdultArea {
            attested_18_plus: true,
        },
    )
    .unwrap();
    assert_eq!(run(&fake, generate(doc)), Err(ErrorKind::ConsentRequired));
    run(
        &fake,
        Command::RecordConsent {
            engine: ENGINE,
            notice_version: 1,
        },
    )
    .unwrap();
    run(&fake, generate(doc)).unwrap();
    run(&fake, Command::RevokeConsent { engine: ENGINE }).unwrap();
    assert_eq!(run(&fake, generate(doc)), Err(ErrorKind::ConsentRequired));
}

#[test]
fn export_needs_every_kept_question_approved_and_students_do_not_see_drafts() {
    let fake = Fake::new();
    adult_with_consent(&fake);
    let Ok(Reply::Generated(g)) = run(&fake, generate(bundled_doc(&fake))) else {
        panic!()
    };
    let Ok(Reply::SetForReview(review)) = run(&fake, Command::GetSetForReview { id: g.set }) else {
        panic!()
    };
    let export = Command::ExportSet {
        id: g.set,
        path: "x.readclue".into(),
    };
    for q in &review.questions[..3] {
        run(
            &fake,
            Command::ReviewQuestion {
                id: q.id,
                decision: Decision::Approve,
            },
        )
        .unwrap();
    }
    run(
        &fake,
        Command::ReviewQuestion {
            id: review.questions[3].id,
            decision: Decision::Reject,
        },
    )
    .unwrap();
    assert_eq!(
        run(&fake, export.clone()),
        Err(ErrorKind::NotAllApproved { pending: 1 })
    );

    run(&fake, Command::LeaveAdultArea).unwrap();
    assert!(sets(&fake).iter().all(|s| s.id != g.set));
    assert_eq!(
        run(&fake, Command::StartPractice { set: g.set }),
        Err(ErrorKind::NotAllApproved { pending: 1 })
    );

    run(
        &fake,
        Command::EnterAdultArea {
            attested_18_plus: true,
        },
    )
    .unwrap();
    let last = review.questions[4].id;
    run(
        &fake,
        Command::ReviewQuestion {
            id: last,
            decision: Decision::Approve,
        },
    )
    .unwrap();
    assert!(matches!(run(&fake, export), Ok(Reply::Exported { .. })));
    let Ok(Reply::Session(s)) = run(&fake, Command::StartPractice { set: g.set }) else {
        panic!()
    };
    assert_eq!(s.questions.len(), 4, "rejected question is left out");

    let edit = Decision::Edit(review.questions[0].content.clone());
    run(
        &fake,
        Command::ReviewQuestion {
            id: review.questions[0].id,
            decision: edit,
        },
    )
    .unwrap();
    assert!(
        sets(&fake)
            .iter()
            .any(|s| s.id == g.set && s.origin == SetOrigin::AiDraft)
    );
}

#[test]
fn bundled_practice_grades_keeps_first_answer_and_schedules_mistakes() {
    let fake = Fake::new();
    let set = sets(&fake)[0].id;
    let Ok(Reply::Session(s)) = run(&fake, Command::StartPractice { set }) else {
        panic!()
    };
    assert_eq!(s.questions.len(), 5);
    let q = &s.questions[0];
    let answer = |option| Command::SubmitAnswer {
        session: s.id,
        question: q.id,
        option,
    };
    let Ok(Reply::Answer(probe)) = run(&fake, answer(q.options[0].id)) else {
        panic!()
    };
    // Chọn lại: kết quả lần đầu không đổi.
    let Ok(Reply::Answer(again)) = run(&fake, answer(q.options[1].id)) else {
        panic!()
    };
    assert_eq!(again, probe);

    let wrong = q
        .options
        .iter()
        .find(|o| o.id != probe.correct_option)
        .unwrap()
        .id;
    let Ok(Reply::Session(s2)) = run(&fake, Command::StartPractice { set }) else {
        panic!()
    };
    let Ok(Reply::Answer(a)) = run(
        &fake,
        Command::SubmitAnswer {
            session: s2.id,
            question: q.id,
            option: wrong,
        },
    ) else {
        panic!()
    };
    assert!(!a.correct && a.next_review.is_some());

    let Ok(Reply::Document(doc)) = run(&fake, Command::GetDocument { id: q.document }) else {
        panic!()
    };
    let span = a.evidence[0];
    let quoted = doc.text.get(span.start as usize..span.end as usize);
    assert!(
        quoted.is_some_and(|t| !t.is_empty()),
        "span on char boundary"
    );

    let Ok(Reply::Session(review)) = run(&fake, Command::StartReview) else {
        panic!()
    };
    assert_eq!(review.kind, SessionKind::Review);
    assert_eq!(review.questions[0].id, q.id);
    assert_ne!(review.questions[0].options, q.options, "options reordered");

    run(&fake, Command::DeleteStudentData).unwrap();
    let Ok(Reply::Session(empty)) = run(&fake, Command::StartReview) else {
        panic!()
    };
    assert!(empty.questions.is_empty());
}

#[test]
fn saving_text_outside_length_limits_fails() {
    let fake = Fake::new();
    let save = |words: usize| Command::SaveDocument {
        title: "t".into(),
        text: "chữ ".repeat(words),
        source: SourceKind::Paste,
    };
    assert_eq!(
        run(&fake, save(149)),
        Err(ErrorKind::TextLength {
            words: 149,
            min: 150,
            max: 1500
        })
    );
    assert!(matches!(run(&fake, save(150)), Ok(Reply::Document(_))));
}

#[test]
fn every_error_kind_can_be_produced() {
    let kinds = all_error_kinds();
    let distinct: HashSet<_> = kinds.iter().map(std::mem::discriminant).collect();
    assert_eq!(distinct.len(), 32);
    let fake = Fake::new();
    for kind in kinds {
        fake.fail_next(kind.clone());
        assert_eq!(run(&fake, Command::ListDocuments), Err(kind));
    }
    assert!(
        run(&fake, Command::ListDocuments).is_ok(),
        "fail_next is one-shot"
    );
}

#[test]
fn fail_scenario_applies_until_changed() {
    let fake = Fake::new();
    let error = AppError {
        kind: ErrorKind::Offline,
        retryable: true,
    };
    fake.set_scenario(Scenario::Fail(error.clone()));
    for _ in 0..2 {
        let job = fake.submit(Command::ListSets);
        assert_eq!(
            terminal(&fake.drain_events(), job),
            EventBody::Failed(error.clone())
        );
    }
    fake.set_scenario(Scenario::Succeed);
    assert!(run(&fake, Command::ListSets).is_ok());
}

#[test]
fn slow_job_delivers_events_over_time_and_wakes() {
    let fake = Fake::new();
    adult_with_consent(&fake);
    let doc = bundled_doc(&fake);
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = wakes.clone();
    fake.set_waker(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    fake.set_scenario(Scenario::Slow {
        step: Duration::from_millis(30),
    });
    let started = Instant::now();
    let job = fake.submit(generate(doc));
    let events = wait(&fake, job);
    assert!(started.elapsed() >= Duration::from_millis(60));
    assert!(matches!(terminal(&events, job), EventBody::Done(_)));
    assert!(wakes.load(Ordering::SeqCst) >= 2);
}

#[test]
fn cancel_ends_the_job_quickly_and_leaves_no_data() {
    let fake = Fake::new();
    adult_with_consent(&fake);
    let doc = bundled_doc(&fake);
    let before = sets(&fake).len();
    fake.set_scenario(Scenario::Slow {
        step: Duration::from_millis(40),
    });
    let job = fake.submit(generate(doc));
    let started = Instant::now();
    fake.cancel(job);
    fake.cancel(job);
    let mut events = wait(&fake, job);
    assert!(started.elapsed() < Duration::from_secs(2));
    std::thread::sleep(Duration::from_millis(300));
    events.extend(fake.drain_events());
    assert_eq!(terminal(&events, job), EventBody::Cancelled);
    fake.set_scenario(Scenario::Succeed);
    assert_eq!(sets(&fake).len(), before);

    let done = fake.submit(Command::ListSets);
    fake.cancel(done);
    assert!(matches!(
        terminal(&fake.drain_events(), done),
        EventBody::Done(_)
    ));
}

#[test]
fn second_ai_job_is_busy_while_other_commands_run() {
    let fake = Fake::new();
    adult_with_consent(&fake);
    let doc = bundled_doc(&fake);
    fake.set_scenario(Scenario::Slow {
        step: Duration::from_secs(60),
    });
    let first = fake.submit(generate(doc));
    fake.set_scenario(Scenario::Succeed);
    assert_eq!(run(&fake, generate(doc)), Err(ErrorKind::Busy));
    assert!(run(&fake, Command::ListDocuments).is_ok());
    fake.cancel(first);
    fake.drain_events();
    assert!(run(&fake, generate(doc)).is_ok());
}

#[test]
fn waker_may_drain_without_deadlock() {
    let fake = Arc::new(Fake::new());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (weak, sink): (Weak<Fake>, _) = (Arc::downgrade(&fake), seen.clone());
    fake.set_waker(Arc::new(move || {
        if let Some(f) = weak.upgrade() {
            sink.lock().unwrap().extend(f.drain_events());
        }
    }));
    let job = fake.submit(Command::ListSets);
    assert!(matches!(
        terminal(&seen.lock().unwrap(), job),
        EventBody::Done(_)
    ));
}

#[test]
fn document_list_reports_source() {
    let fake = Fake::new();
    run(
        &fake,
        Command::SaveDocument {
            title: "t".into(),
            text: "chữ ".repeat(150),
            source: SourceKind::Paste,
        },
    )
    .unwrap();
    let Ok(Reply::Documents(listed)) = run(&fake, Command::ListDocuments) else {
        panic!()
    };
    let sources: Vec<_> = listed.iter().map(|d| d.source).collect();
    assert_eq!(sources, [SourceKind::Bundled, SourceKind::Paste]);
}

#[test]
fn importing_a_waiting_set_needs_the_adult_area_and_never_approves_it() {
    let fake = Fake::new();
    let import = || {
        run(
            &fake,
            Command::ImportSet {
                path: "x.readclue".into(),
            },
        )
    };
    let Ok(Reply::SetSummary(first)) = import() else {
        panic!()
    };
    assert_eq!(first.origin, SetOrigin::AdultApproved);
    assert_eq!(import(), Ok(Reply::SetSummary(first.clone())));

    adult_with_consent(&fake);
    let review = || run(&fake, Command::GetSetForReview { id: first.id });
    let Ok(Reply::SetForReview(before)) = review() else {
        panic!()
    };
    let item = &before.questions[0];
    run(
        &fake,
        Command::ReviewQuestion {
            id: item.id,
            decision: Decision::Edit(item.content.clone()),
        },
    )
    .unwrap();
    let waiting = review();

    let Ok(Reply::SetSummary(summary)) = import() else {
        panic!()
    };
    assert_eq!(
        (summary.id, summary.origin, summary.approved),
        (first.id, SetOrigin::AiDraft, 4)
    );
    run(&fake, Command::LeaveAdultArea).unwrap();
    assert_eq!(import(), Err(ErrorKind::AdultRequired));

    adult_with_consent(&fake);
    assert_eq!(review(), waiting);
}

#[test]
fn fake_marks_ai_sets_and_shows_cli_details() {
    let fake = Fake::new();
    let sets = |fake: &Fake| match run(fake, Command::ListSets) {
        Ok(Reply::Sets(sets)) => sets,
        other => panic!("{other:?}"),
    };
    assert!(sets(&fake).iter().all(|s| s.ai_generated));
    let set = sets(&fake)[0].id;
    let Ok(Reply::Session(session)) = run(&fake, Command::StartPractice { set }) else {
        panic!()
    };
    assert!(session.questions.iter().all(|q| q.ai_generated));

    run(
        &fake,
        Command::EnterAdultArea {
            attested_18_plus: true,
        },
    )
    .unwrap();
    let Ok(Reply::Engines(engines)) = run(&fake, Command::ListEngines) else {
        panic!()
    };
    for engine in engines {
        let uses_cli = engine.id == EngineId::ClaudeCode || engine.id == EngineId::Codex;
        assert_eq!(engine.cli.is_some(), uses_cli, "{:?}", engine.id);
    }
}

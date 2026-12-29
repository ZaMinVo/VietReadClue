mod support;

use std::path::PathBuf;
use std::process::Command as Process;
use std::time::Duration;

use rc_contract::*;
use support::{App, Clock};

fn dir() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("readclue.db");
    (dir, db)
}

#[test]
fn data_survives_reopening_and_adult_area_does_not() {
    let (_dir, db) = dir();
    let document;
    {
        let app = App::open(&db);
        app.adult();
        document = app.save();
    }
    let app = App::open(&db);
    assert_eq!(
        app.done(Command::GetDocument { id: document.id }),
        Reply::Document(document)
    );
    assert_eq!(app.error(Command::ListEngines), ErrorKind::AdultRequired);
}

#[test]
fn newer_database_is_refused_and_left_untouched() {
    let (_dir, db) = dir();
    let connection = rusqlite::Connection::open(&db).unwrap();
    connection
        .execute_batch("PRAGMA user_version = 2;")
        .unwrap();
    drop(connection);
    let before = std::fs::read(&db).unwrap();
    let opened = rc_service::Service::open_with(
        &db,
        std::sync::Arc::new(support::FakeEngines::default()),
        std::sync::Arc::new(|| Clock::new().today()),
    );
    assert!(matches!(opened, Err(e) if e.kind == ErrorKind::Storage));
    assert_eq!(std::fs::read(&db).unwrap(), before);
}

#[test]
fn drafts_stay_in_the_adult_area_until_every_question_is_approved() {
    let (_dir, db) = dir();
    let app = App::open(&db);
    let (_, set) = app.draft();
    assert_eq!(app.sets()[0].origin, SetOrigin::AiDraft);
    assert_eq!(
        app.error(Command::StartPractice { set }),
        ErrorKind::NotAllApproved { pending: 5 }
    );
    app.done(Command::LeaveAdultArea);
    assert!(app.sets().is_empty());
    app.adult();
    app.approve_all(set);
    app.done(Command::LeaveAdultArea);
    assert_eq!(app.sets()[0].origin, SetOrigin::AdultApproved);
    let session = app.practice(set);
    assert_eq!(session.questions.len(), 5);
}

#[test]
fn edit_returns_to_pending_and_invalid_edit_is_refused() {
    let (_dir, db) = dir();
    let app = App::open(&db);
    let (_, set) = app.draft();
    app.approve_all(set);
    let item = app.review_set(set).questions.remove(0);

    let mut broken = item.content.clone();
    broken.options.pop();
    assert_eq!(
        app.error(Command::ReviewQuestion {
            id: item.id,
            decision: Decision::Edit(broken)
        }),
        ErrorKind::SetInvalid
    );
    assert_eq!(app.sets()[0].origin, SetOrigin::AdultApproved);

    let mut edited = item.content.clone();
    edited.stem = "Papa quebec romeo?".into();
    app.done(Command::ReviewQuestion {
        id: item.id,
        decision: Decision::Edit(edited.clone()),
    });
    let after = app.review_set(set);
    assert_eq!(after.questions[0].status, ReviewStatus::Pending);
    assert_eq!(after.questions[0].content, edited);
    assert_eq!(after.summary.origin, SetOrigin::AiDraft);
}

#[test]
fn first_answer_stands_and_mistakes_follow_the_schedule() {
    let (_dir, db) = dir();
    let clock = Clock::new();
    let app = App::with_clock(&db, clock.clone());
    let (_, set) = app.draft();
    app.approve_all(set);
    let session = app.practice(set);
    let question = &session.questions[0];
    let first = app.answer(session.id, question, false);
    assert!(!first.correct);
    assert_eq!(first.next_review, clock.today().next_day());
    assert_eq!(app.answer(session.id, question, true), first);

    // Chưa tới hạn thì chưa ôn.
    assert_eq!(app.analytics().due_reviews, 0);
    clock.0.store(1, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(app.analytics().due_reviews, 1);
    let Reply::Session(review) = app.done(Command::StartReview) else {
        panic!("không có lượt ôn")
    };
    assert_eq!(review.kind, SessionKind::Review);
    assert_eq!(review.questions.len(), 1);
    assert_ne!(review.questions[0].options, question.options);
    assert!(app.answer(review.id, &review.questions[0], true).correct);
    assert_eq!(app.analytics().due_reviews, 0);
}

#[test]
fn reported_question_is_not_asked_again() {
    let (_dir, db) = dir();
    let app = App::open(&db);
    let (_, set) = app.draft();
    app.approve_all(set);
    let id = app.practice(set).questions[0].id;
    app.done(Command::ReportQuestion {
        id,
        reason: ReportReason::WrongAnswer,
    });
    assert!(app.practice(set).questions.iter().all(|q| q.id != id));
}

#[test]
fn deleting_student_data_keeps_documents_and_sets() {
    let (_dir, db) = dir();
    let app = App::open(&db);
    let (document, set) = app.draft();
    app.approve_all(set);
    let session = app.practice(set);
    app.answer(session.id, &session.questions[0], false);
    app.done(Command::DeleteStudentData);
    assert_eq!(app.analytics().answered, 0);
    assert_eq!(app.sets().len(), 1);
    assert!(matches!(
        app.done(Command::GetDocument { id: document.id }),
        Reply::Document(_)
    ));
    app.done(Command::DeleteDocument { id: document.id });
    assert!(app.sets().is_empty());
}

#[test]
fn student_export_lists_answers_without_secrets() {
    let (dir, db) = dir();
    let app = App::open(&db);
    let (_, set) = app.draft();
    app.approve_all(set);
    let session = app.practice(set);
    app.answer(session.id, &session.questions[0], false);
    let path = dir.path().join("hoc-sinh.json");
    let Reply::Exported { bytes, .. } = app.done(Command::ExportStudentData { path: path.clone() })
    else {
        panic!()
    };
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text.len() as u64, bytes);
    assert!(text.contains(&session.questions[0].stem));
    assert!(!text.contains("claude") && !text.contains("consent"));
}

#[test]
fn set_file_round_trip_does_not_duplicate_and_changed_content_makes_a_new_set() {
    let (dir, db) = dir();
    let app = App::open(&db);
    let (_, set) = app.draft();
    let path = dir.path().join("bo.readclue");
    assert_eq!(
        app.error(Command::ExportSet {
            id: set,
            path: path.clone()
        }),
        ErrorKind::NotAllApproved { pending: 5 }
    );
    app.approve_all(set);
    app.done(Command::ExportSet {
        id: set,
        path: path.clone(),
    });

    // Cùng set_id, cùng nội dung: vẫn là bộ cũ, giữ lịch sử.
    let session = app.practice(set);
    app.answer(session.id, &session.questions[0], true);
    let Reply::SetSummary(again) = app.done(Command::ImportSet { path: path.clone() }) else {
        panic!()
    };
    assert_eq!(again.id, set);
    assert_eq!(app.sets().len(), 1);
    assert_eq!(app.analytics().answered, 1);

    // Cùng set_id, khác nội dung: bộ mới, nhập lần nữa vẫn chỉ một bộ mới.
    let changed = std::fs::read_to_string(&path)
        .unwrap()
        .replace("Theo bài.", "Theo bài đọc.");
    let other = dir.path().join("khac.readclue");
    std::fs::write(&other, changed).unwrap();
    let Reply::SetSummary(new) = app.done(Command::ImportSet {
        path: other.clone(),
    }) else {
        panic!()
    };
    assert_ne!(new.id, set);
    assert_eq!(new.origin, SetOrigin::AdultApproved);
    let Reply::SetSummary(repeat) = app.done(Command::ImportSet { path: other }) else {
        panic!()
    };
    assert_eq!(repeat.id, new.id);
    assert_eq!(app.sets().len(), 2);

    // Máy khác nhập file gốc: giữ nguyên set_id.
    let (_other_dir, other_db) = self::dir();
    let second = App::open(&other_db);
    let Reply::SetSummary(imported) = second.done(Command::ImportSet { path }) else {
        panic!()
    };
    assert_eq!((imported.id, imported.approved), (set, 5));
}

#[test]
fn broken_import_leaves_nothing() {
    let (dir, db) = dir();
    let app = App::open(&db);
    let path = dir.path().join("hong.readclue");
    std::fs::write(&path, "{\"format\":\"readclue-set\",\"version\":1}").unwrap();
    assert_eq!(
        app.error(Command::ImportSet { path }),
        ErrorKind::SetInvalid
    );
    assert_eq!(
        app.error(Command::ImportSet {
            path: dir.path().join("khong-co")
        }),
        ErrorKind::NotFound
    );
    assert!(app.done(Command::ListDocuments) == Reply::Documents(Vec::new()));
}

#[test]
fn engine_commands_report_status_consent_and_preview() {
    let (_dir, db) = dir();
    let app = App::open(&db);
    app.adult();
    let document = app.save();
    let Reply::Outbound(preview) = app.done(Command::PreviewOutbound {
        document: document.id,
        engine: EngineId::ClaudeCode,
    }) else {
        panic!()
    };
    assert_eq!(preview.provider, "Anthropic");
    app.done(Command::SignOut {
        engine: EngineId::ClaudeCode,
    });
    app.done(Command::RecordConsent {
        engine: EngineId::ClaudeCode,
        notice_version: CONSENT_NOTICE_VERSION,
    });
    let generate = Command::GenerateQuiz {
        document: document.id,
        engine: EngineId::ClaudeCode,
        level: Level::NhanBiet,
    };
    assert_eq!(app.error(generate.clone()), ErrorKind::NotSignedIn);
    let Reply::Engines(engines) = app.done(Command::ListEngines) else {
        panic!()
    };
    let claude = engines
        .iter()
        .find(|e| e.id == EngineId::ClaudeCode)
        .unwrap();
    assert_eq!(
        (claude.state, claude.consented),
        (EngineState::SignedOut, true)
    );
    app.done(Command::SignIn {
        engine: EngineId::ClaudeCode,
    });
    app.done(Command::RevokeConsent {
        engine: EngineId::ClaudeCode,
    });
    assert_eq!(app.error(generate), ErrorKind::ConsentRequired);
}

/// Đồng ý ghi theo thông báo cũ (hoặc lạ) không còn hiệu lực: phải hỏi lại.
#[test]
fn consent_for_another_notice_version_is_asked_again() {
    let (_dir, db) = dir();
    let app = App::open(&db);
    app.adult();
    let document = app.save();
    for notice_version in [CONSENT_NOTICE_VERSION - 1, CONSENT_NOTICE_VERSION + 1] {
        app.done(Command::RecordConsent {
            engine: EngineId::ClaudeCode,
            notice_version,
        });
        assert_eq!(
            app.error(Command::GenerateQuiz {
                document: document.id,
                engine: EngineId::ClaudeCode,
                level: Level::NhanBiet,
            }),
            ErrorKind::ConsentRequired
        );
        let Reply::Engines(engines) = app.done(Command::ListEngines) else {
            panic!()
        };
        assert!(engines.iter().all(|e| !e.consented));
    }
}

const CHILD_DB: &str = "RC_SERVICE_TEST_CHILD_DB";

/// Tiến trình con: trả lời một câu rồi tự kết liễu ngay khi nhận `Done`,
/// không đóng cơ sở dữ liệu, không chạy hàm hủy nào.
#[test]
fn force_close_child() {
    let Some(db) = std::env::var_os(CHILD_DB) else {
        return;
    };
    let app = App::open(&PathBuf::from(db));
    let (_, set) = app.draft();
    app.approve_all(set);
    let session = app.practice(set);
    app.answer(session.id, &session.questions[0], false);
    std::process::abort();
}

#[test]
fn force_close_does_not_lose_an_answer() {
    let (_dir, db) = dir();
    let status = Process::new(std::env::current_exe().unwrap())
        .args(["--exact", "force_close_child", "--test-threads=1"])
        .env(CHILD_DB, &db)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(!status.success(), "tiến trình con phải bị abort");
    std::thread::sleep(Duration::from_millis(10));
    let app = App::open(&db);
    assert_eq!(app.analytics().answered, 1);
}

#[cfg(target_os = "macos")]
#[test]
fn import_file_returns_a_draft_and_saves_nothing() {
    let fixtures =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../rc-import/tests/fixtures");
    let dir = tempfile::tempdir().unwrap();
    let env = App::open(&dir.path().join("rc.db"));
    let Reply::Draft(draft) = env.done(Command::ImportFile {
        path: fixtures.join("chu.pdf"),
    }) else {
        panic!("chờ Draft");
    };
    assert_eq!(draft.source, SourceKind::Pdf);
    assert!(draft.text.starts_with("Bà Tư"));
    assert_eq!(
        env.error(Command::ImportFile {
            path: fixtures.join("khoa.pdf")
        }),
        ErrorKind::PdfLocked
    );
    assert!(matches!(
        env.done(Command::ListDocuments),
        Reply::Documents(list) if list.is_empty()
    ));
}

//! Bài có sẵn (task 6.2, ADR-0006): mở app là có, không nhân đôi, không ghi đè
//! dữ liệu và không tự hồi lại bộ người dùng đã xóa.

mod support;

use std::collections::BTreeSet;
use std::path::PathBuf;

use rc_contract::*;
use serde_json::Value;
use support::{App, Clock};

fn dir() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("readclue.db");
    (dir, db)
}

fn shipped(db: &std::path::Path) -> App {
    App::shipped(db, Clock::new())
}

fn files() -> Vec<(PathBuf, Value)> {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/sets");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let json = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            (path, json)
        })
        .collect()
}

fn all_sets(app: &App) -> Vec<SetSummary> {
    match app.done(Command::ListSets) {
        Reply::Sets(sets) => sets,
        other => panic!("{other:?}"),
    }
}

fn answer_one(app: &App, set: SetId) {
    let session = app.practice(set);
    let question = &session.questions[0];
    app.done(Command::SubmitAnswer {
        session: session.id,
        question: question.id,
        option: question.options[0].id,
    });
}

fn answered(app: &App) -> u32 {
    match app.done(Command::GetAnalytics) {
        Reply::Analytics(analytics) => analytics.answered,
        other => panic!("{other:?}"),
    }
}

/// Đưa cơ sở dữ liệu về như bản app chưa có bài kèm sẵn.
fn forget_seeding(db: &std::path::Path) {
    rusqlite::Connection::open(db)
        .unwrap()
        .execute_batch("DROP TABLE bundled_seen")
        .unwrap();
}

fn delete_all_documents(app: &App) {
    for set in all_sets(app) {
        app.done(Command::DeleteDocument { id: set.document });
    }
}

#[test]
fn a_new_database_has_every_bundled_set_ready_for_students() {
    let (_dir, db) = dir();
    let app = shipped(&db);
    let files = files();
    assert_eq!(files.len(), 10);

    let sets = all_sets(&app);
    let expected: BTreeSet<String> = files
        .iter()
        .map(|(_, json)| json["set_id"].as_str().unwrap().to_owned())
        .collect();
    let found: BTreeSet<String> = sets.iter().map(|set| set.id.0.to_string()).collect();
    assert_eq!(found, expected);
    assert_eq!(sets.iter().map(|set| set.questions).sum::<u32>(), 90);
    for set in &sets {
        assert_eq!(set.origin, SetOrigin::Bundled);
        assert_eq!((set.questions, set.approved), (9, 9));
        let Reply::Document(document) = app.done(Command::GetDocument { id: set.document }) else {
            panic!("không phải bài đọc");
        };
        assert_eq!(document.source, SourceKind::Bundled);
        assert!(!app.practice(set.id).questions.is_empty());
    }
    answer_one(&app, sets[0].id);
    assert_eq!(answered(&app), 1);
}

#[test]
fn reopening_neither_duplicates_nor_loses_answers() {
    let (_dir, db) = dir();
    let app = shipped(&db);
    let before = all_sets(&app);
    answer_one(&app, before[0].id);
    drop(app);

    let app = shipped(&db);
    assert_eq!(all_sets(&app), before);
    assert_eq!(answered(&app), 1);
}

#[test]
fn a_deleted_bundled_set_stays_deleted() {
    let (_dir, db) = dir();
    let app = shipped(&db);
    let gone = all_sets(&app).remove(0);
    app.adult();
    app.done(Command::DeleteDocument { id: gone.document });
    drop(app);

    let app = shipped(&db);
    let sets = all_sets(&app);
    assert_eq!(sets.len(), 9);
    assert!(sets.iter().all(|set| set.id != gone.id));
}

#[test]
fn a_set_already_imported_by_hand_is_left_as_it_is() {
    let (_dir, db) = dir();
    let app = shipped(&db);
    app.adult();
    delete_all_documents(&app);
    let Reply::SetSummary(imported) = app.done(Command::ImportSet {
        path: files()[0].0.clone(),
    }) else {
        panic!("không nhập được");
    };
    answer_one(&app, imported.id);
    drop(app);
    forget_seeding(&db);

    let app = shipped(&db);
    let sets = all_sets(&app);
    assert_eq!(sets.len(), 10);
    assert!(sets.contains(&imported), "bộ đã nhập bị đổi");
    assert_eq!(answered(&app), 1);
}

#[test]
fn question_ids_taken_by_another_set_do_not_stop_the_app_from_opening() {
    let (dir, db) = dir();
    let app = shipped(&db);
    app.adult();
    delete_all_documents(&app);
    let mut json = files()[0].1.clone();
    json["set_id"] = Value::from("00000000-0000-4000-8000-000000000001");
    let other = dir.path().join("khac.readclue");
    std::fs::write(&other, serde_json::to_vec(&json).unwrap()).unwrap();
    app.done(Command::ImportSet { path: other });
    drop(app);
    forget_seeding(&db);

    let app = shipped(&db);
    assert_eq!(all_sets(&app).len(), 11);
}

#[test]
fn rejecting_keeps_the_bundled_label_and_editing_drops_it() {
    let (_dir, db) = dir();
    let app = shipped(&db);
    app.adult();
    let set = all_sets(&app)[0].id;
    let mut items = app.review_set(set).questions;

    app.done(Command::ReviewQuestion {
        id: items.remove(0).id,
        decision: Decision::Reject,
    });
    assert_eq!(app.review_set(set).summary.origin, SetOrigin::Bundled);

    let item = items.remove(0);
    let mut edited = item.content.clone();
    edited.explanation = "Người lớn viết lại.".into();
    app.done(Command::ReviewQuestion {
        id: item.id,
        decision: Decision::Edit(edited),
    });
    assert_eq!(app.review_set(set).summary.origin, SetOrigin::AiDraft);
    app.done(Command::ReviewQuestion {
        id: item.id,
        decision: Decision::Approve,
    });
    assert_eq!(app.review_set(set).summary.origin, SetOrigin::AdultApproved);
}

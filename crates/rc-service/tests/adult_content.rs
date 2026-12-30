//! Scenario của `openspec/changes/restrict-bundled-deletion`: ai xóa được bài
//! kèm sẵn, và nhập file không đổi trạng thái duyệt. Chạy trên lõi thật với đủ
//! 10 bài kèm sẵn.

mod support;

use std::path::{Path, PathBuf};

use rc_contract::*;
use support::{App, Clock};

fn dir() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("readclue.db");
    (dir, db)
}

fn shipped(db: &Path) -> App {
    App::shipped(db, Clock::new())
}

fn documents(app: &App) -> Vec<DocumentSummary> {
    match app.done(Command::ListDocuments) {
        Reply::Documents(documents) => documents,
        other => panic!("{other:?}"),
    }
}

fn leave(app: &App) {
    app.done(Command::LeaveAdultArea);
}

fn delete(app: &App, id: DocumentId) -> EventBody {
    app.run(Command::DeleteDocument { id })
}

fn import(app: &App, path: &Path) -> EventBody {
    app.run(Command::ImportSet { path: path.into() })
}

fn imported(app: &App, path: &Path) -> SetSummary {
    match import(app, path) {
        EventBody::Done(Reply::SetSummary(summary)) => summary,
        other => panic!("chờ SetSummary, nhận {other:?}"),
    }
}

fn adult_required() -> EventBody {
    EventBody::Failed(AppError {
        kind: ErrorKind::AdultRequired,
        retryable: false,
    })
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

fn review(app: &App, id: QuestionId, decision: Decision) {
    app.done(Command::ReviewQuestion { id, decision });
}

/// Đưa một câu về chờ duyệt mà không đổi nội dung.
fn back_to_pending(app: &App, item: &ReviewItem) {
    review(app, item.id, Decision::Edit(item.content.clone()));
}

/// Không xóa được, và danh sách bài, bộ câu hỏi, bài làm đều như trước.
fn refuses_to_delete(app: &App, id: DocumentId) {
    let before = (documents(app), app.sets(), app.analytics().answered);
    assert_eq!(delete(app, id), adult_required());
    let after = (documents(app), app.sets(), app.analytics().answered);
    assert_eq!(after, before, "bị từ chối nhưng dữ liệu vẫn đổi");
}

// Requirement: Chỉ khu người lớn xóa được bài kèm sẵn

#[test]
fn adult_deletes_a_bundled_document_for_good() {
    let (_dir, db) = dir();
    let app = shipped(&db);
    let gone = app.sets()[0].clone();
    answer_one(&app, gone.id);
    app.adult();
    assert_eq!(documents(&app).len(), 10);

    assert_eq!(delete(&app, gone.document), EventBody::Done(Reply::Unit));
    let left = documents(&app);
    assert_eq!(left.len(), 9);
    assert!(left.iter().all(|d| d.id != gone.document));
    assert!(app.sets().iter().all(|s| s.id != gone.id));
    assert_eq!(app.analytics().answered, 0);
    drop(app);

    assert_eq!(documents(&shipped(&db)), left, "bài đã xóa hồi lại");
}

#[test]
fn student_cannot_delete_a_bundled_document() {
    let (_dir, db) = dir();
    let app = shipped(&db);
    let set = app.sets()[0].clone();
    answer_one(&app, set.id);

    refuses_to_delete(&app, set.document);
    assert_eq!(documents(&app).len(), 10);
    assert_eq!(app.analytics().answered, 1);
}

#[test]
fn leaving_the_adult_area_ends_the_right_to_delete() {
    let (_dir, db) = dir();
    let app = shipped(&db);
    app.adult();
    leave(&app);

    refuses_to_delete(&app, documents(&app)[0].id);
}

#[test]
fn reopening_the_app_ends_the_right_to_delete() {
    let (_dir, db) = dir();
    let app = shipped(&db);
    app.adult();
    drop(app);

    let app = shipped(&db);
    refuses_to_delete(&app, documents(&app)[0].id);
}

#[test]
fn a_bundled_document_stays_protected_after_its_questions_are_edited() {
    let (_dir, db) = dir();
    let app = shipped(&db);
    app.adult();
    let set = app.sets()[0].clone();
    let item = app.review_set(set.id).questions.remove(0);
    let mut edited = item.content.clone();
    edited.explanation = "Người lớn viết lại.".into();
    review(&app, item.id, Decision::Edit(edited));
    review(&app, item.id, Decision::Approve);
    assert_eq!(
        app.review_set(set.id).summary.origin,
        SetOrigin::AdultApproved
    );
    leave(&app);

    refuses_to_delete(&app, set.document);
}

// Requirement: Bài không kèm sẵn vẫn xóa được như cũ

#[test]
fn student_deletes_a_pasted_document() {
    let (_dir, db) = dir();
    let app = shipped(&db);
    let pasted = app.save();
    assert_eq!(pasted.source, SourceKind::Paste);

    assert_eq!(delete(&app, pasted.id), EventBody::Done(Reply::Unit));
    let left = documents(&app);
    assert_eq!(left.len(), 10);
    assert!(left.iter().all(|d| d.id != pasted.id));
}

#[test]
fn a_bundled_document_imported_again_from_a_file_can_be_deleted_by_a_student() {
    let (dir, db) = dir();
    let app = shipped(&db);
    app.adult();
    let original = app.sets()[0].clone();
    let path = dir.path().join("kem-san.readclue");
    app.done(Command::ExportSet {
        id: original.id,
        path: path.clone(),
    });
    app.done(Command::DeleteDocument {
        id: original.document,
    });
    let again = imported(&app, &path);
    assert_eq!(again.id, original.id);
    leave(&app);
    let listed = documents(&app);
    let source = listed.iter().find(|d| d.id == again.document);
    assert_eq!(source.unwrap().source, SourceKind::SetFile);

    assert_eq!(delete(&app, again.document), EventBody::Done(Reply::Unit));
    assert_eq!(documents(&app).len(), 9);
}

#[test]
fn deleting_an_unknown_document_is_not_found_in_both_areas() {
    let (_dir, db) = dir();
    let app = shipped(&db);
    let unknown = DocumentId(Uuid::from_u128(1));
    let cmd = || Command::DeleteDocument { id: unknown };

    assert_eq!(app.error(cmd()), ErrorKind::NotFound);
    app.adult();
    assert_eq!(app.error(cmd()), ErrorKind::NotFound);
    assert_eq!(documents(&app).len(), 10);
}

// Requirement: Nhập file không đổi trạng thái duyệt

/// Bộ 5 câu đã duyệt đủ, đã xuất ra file và có 1 câu trả lời; đang ở khu người lớn.
fn exported() -> (App, tempfile::TempDir, SetId, PathBuf) {
    let (dir, db) = dir();
    let app = App::open(&db);
    let (_, set) = app.draft();
    app.approve_all(set);
    let path = dir.path().join("cu.readclue");
    app.done(Command::ExportSet {
        id: set,
        path: path.clone(),
    });
    answer_one(&app, set);
    (app, dir, set, path)
}

/// Như [`exported`], rồi 1 câu bị đưa về chờ duyệt mà không đổi nội dung.
fn waiting_again() -> (App, tempfile::TempDir, SetId, PathBuf) {
    let (app, dir, set, path) = exported();
    back_to_pending(&app, &app.review_set(set).questions[0]);
    let summary = app.review_set(set).summary;
    assert_eq!(
        (summary.origin, summary.approved, summary.questions),
        (SetOrigin::AiDraft, 4, 5)
    );
    (app, dir, set, path)
}

#[test]
fn student_reimporting_an_approved_set_gets_the_existing_one() {
    let (app, _dir, set, path) = exported();
    let review = app.review_set(set);
    leave(&app);

    assert_eq!(imported(&app, &path), review.summary);
    assert_eq!(app.sets(), std::slice::from_ref(&review.summary));
    assert_eq!(documents(&app).len(), 1);
    assert_eq!(app.analytics().answered, 1);
    app.adult();
    assert_eq!(app.review_set(set), review);
}

#[test]
fn student_cannot_approve_a_waiting_set_by_importing_its_old_file() {
    let (app, _dir, set, path) = waiting_again();
    let review = app.review_set(set);
    leave(&app);

    assert_eq!(import(&app, &path), adult_required());
    assert_eq!(app.sets(), [], "học sinh thấy bộ đang chờ duyệt");
    app.adult();
    assert_eq!(app.sets().len(), 1);
    assert_eq!(app.review_set(set), review);
    assert_eq!(app.analytics().answered, 1);
}

#[test]
fn adult_importing_the_old_file_leaves_a_waiting_set_waiting() {
    let (app, _dir, set, path) = waiting_again();
    let review = app.review_set(set);

    let summary = imported(&app, &path);
    assert_eq!(
        (summary.origin, summary.approved, summary.questions),
        (SetOrigin::AiDraft, 4, 5)
    );
    assert_eq!(summary.id, set);
    assert_eq!(app.sets().len(), 1);
    assert_eq!(app.review_set(set), review);
}

#[test]
fn student_cannot_bring_back_a_set_whose_questions_were_all_rejected() {
    let (app, _dir, set, path) = exported();
    for item in app.review_set(set).questions {
        review(&app, item.id, Decision::Reject);
    }
    leave(&app);

    assert_eq!(import(&app, &path), adult_required());
    assert_eq!(app.sets(), []);
    app.adult();
    assert_eq!(app.sets().len(), 1);
    let questions = app.review_set(set).questions;
    assert_eq!(questions.len(), 5);
    assert!(questions.iter().all(|q| q.status == ReviewStatus::Rejected));
}

#[test]
fn student_imports_a_new_set_and_practises_it_at_once() {
    let (_app, _dir, _, path) = exported();
    let (_other_dir, db) = dir();
    let other = App::open(&db);

    let summary = imported(&other, &path);
    assert_eq!(
        (summary.origin, summary.approved, summary.questions),
        (SetOrigin::AdultApproved, 5, 5)
    );
    assert_eq!(other.sets(), std::slice::from_ref(&summary));
    assert_eq!(other.practice(summary.id).questions.len(), 5);
}

#[test]
fn a_broken_file_does_not_touch_a_waiting_set() {
    let (app, dir, set, path) = waiting_again();
    let review = app.review_set(set);
    let good = std::fs::read(&path).unwrap();
    // Cụt giữa chừng, và JSON đúng cú pháp, đúng mã bộ nhưng không còn câu nào.
    let mut empty: serde_json::Value = serde_json::from_slice(&good).unwrap();
    empty["questions"] = serde_json::json!([]);
    let broken = [
        good[..good.len() / 2].to_vec(),
        serde_json::to_vec(&empty).unwrap(),
    ];
    let path = dir.path().join("hong.readclue");
    for bytes in broken {
        std::fs::write(&path, bytes).unwrap();
        let cmd = || Command::ImportSet { path: path.clone() };
        leave(&app);
        assert_eq!(app.error(cmd()), ErrorKind::SetInvalid);
        app.adult();
        assert_eq!(app.error(cmd()), ErrorKind::SetInvalid);
        assert_eq!(app.sets().len(), 1);
        assert_eq!(app.review_set(set), review);
    }
}

//! Bài có sẵn trong `content/drafts` (task 6.2, ADR-0006) đọc được bằng code của app.
//!
//! Bản nháp chưa giáo viên nào duyệt nên cố ý thiếu `human_review` và `reviewed_on`.
//! Test chỉ thêm hai trường đó vào bản sao trong thư mục tạm để app nhập được.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rc_ai::{AiFailure, CancelFlag, Engine};
use rc_contract::*;
use rc_service::{Engines, Service};
use serde_json::Value;

struct NoEngines;

impl Engines for NoEngines {
    fn state(&self, _: EngineId, _: &CancelFlag) -> EngineState {
        unreachable!("test không gọi AI")
    }

    fn sign_in(
        &self,
        _: EngineId,
        _: &CancelFlag,
        _: &mut dyn FnMut(SignInPrompt),
    ) -> Result<(), AiFailure> {
        unreachable!("test không đăng nhập")
    }

    fn sign_out(&self, _: EngineId) -> Result<(), AppError> {
        unreachable!("test không đăng xuất")
    }

    fn set_api_key(&self, _: EngineId, _: SecretString) -> Result<(), AppError> {
        unreachable!("test không lưu khóa")
    }

    fn engine(&self, _: EngineId) -> Result<(Arc<dyn Engine>, Option<String>), AppError> {
        unreachable!("test không gọi AI")
    }
}

fn run(service: &Service, cmd: Command) -> EventBody {
    let job = service.submit(cmd);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(30) {
        for event in service.drain_events() {
            if event.job == job && !matches!(event.body, EventBody::Progress(_)) {
                return event.body;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("quá 30 giây không có sự kiện kết thúc");
}

fn done(service: &Service, cmd: Command) -> Reply {
    match run(service, cmd) {
        EventBody::Done(reply) => reply,
        other => panic!("lệnh không xong: {other:?}"),
    }
}

fn content_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

fn drafts() -> Vec<(PathBuf, Value)> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(content_dir().join("drafts"))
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

#[test]
fn content_drafts_wait_for_a_teacher_and_the_app_refuses_them() {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::open(&dir.path().join("readclue.db"), Arc::new(NoEngines)).unwrap();
    let review = std::fs::read_to_string(content_dir().join("ban-doc-giao-vien.md")).unwrap();

    let drafts = drafts();
    assert_eq!(drafts.len(), 10);
    for (path, json) in drafts {
        let provenance = &json["provenance"];
        assert_eq!(provenance["ai_generated"], true, "{path:?}");
        assert!(provenance.get("human_review").is_none(), "{path:?}");
        assert!(provenance.get("reviewed_on").is_none(), "{path:?}");
        for question in json["questions"].as_array().unwrap() {
            let stem = question["stem"].as_str().unwrap();
            assert!(review.contains(stem), "bản đọc thiếu câu: {stem}");
        }
        let body = run(&service, Command::ImportSet { path: path.clone() });
        assert!(matches!(body, EventBody::Failed(_)), "{path:?}: {body:?}");
    }
    let Reply::Sets(sets) = done(&service, Command::ListSets) else {
        panic!("không phải danh sách bộ câu");
    };
    assert!(sets.is_empty());
}

#[test]
fn content_reads_with_app_code_ten_passages_ninety_questions() {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::open(&dir.path().join("readclue.db"), Arc::new(NoEngines)).unwrap();
    done(
        &service,
        Command::EnterAdultArea {
            attested_18_plus: true,
        },
    );

    let mut total = 0;
    let mut ids = BTreeSet::new();
    for (n, (path, mut json)) in drafts().into_iter().enumerate() {
        // Chỉ trong thư mục tạm: hai giá trị giả để qua được trình đọc của app.
        json["provenance"]["human_review"] = "all_approved".into();
        json["provenance"]["reviewed_on"] = "2000-01-01".into();
        let copy = dir.path().join(format!("{n}.readclue"));
        std::fs::write(&copy, serde_json::to_vec(&json).unwrap()).unwrap();

        let text = json["document"]["text"].as_str().unwrap();
        let words = text.split_whitespace().count();
        assert!((150..=1500).contains(&words), "{path:?}: {words} từ");

        // Trình đọc chạy bộ lọc rc-core và so từng trích dẫn với bài.
        let body = run(&service, Command::ImportSet { path: copy });
        let EventBody::Done(Reply::SetSummary(summary)) = body else {
            panic!("{path:?}: app không nhập được: {body:?}");
        };
        let Reply::SetForReview(set) = done(&service, Command::GetSetForReview { id: summary.id })
        else {
            panic!("không phải bộ câu");
        };

        assert_eq!(set.questions.len(), 9, "{path:?}");
        let mut levels = HashMap::new();
        for (item, source) in set
            .questions
            .iter()
            .zip(json["questions"].as_array().unwrap())
        {
            *levels.entry(item.content.level).or_insert(0) += 1;
            assert!(ids.insert(item.id.0), "{path:?}: trùng mã câu");
            let evidence = source["evidence"].as_array().unwrap();
            assert_eq!(item.content.evidence.len(), evidence.len(), "{path:?}");
            for (span, source) in item.content.evidence.iter().zip(evidence) {
                assert_eq!(
                    text.get(span.start as usize..span.end as usize),
                    source["quote"].as_str(),
                    "{path:?}"
                );
            }
        }
        for level in [Level::NhanBiet, Level::ThongHieu, Level::VanDung] {
            assert_eq!(levels.get(&level), Some(&3), "{path:?}: {level:?}");
        }
        total += set.questions.len();
    }
    assert_eq!(total, 90);
}

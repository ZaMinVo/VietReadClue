//! Bài có sẵn trong `content/sets` (task 6.2, ADR-0006) nhập được bằng code của app.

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

fn sets() -> Vec<(PathBuf, Value)> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(content_dir().join("sets"))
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
fn content_reads_with_app_code_ten_passages_ninety_questions() {
    let dir = tempfile::tempdir().unwrap();
    let service = Service::open(&dir.path().join("readclue.db"), Arc::new(NoEngines)).unwrap();
    let review = std::fs::read_to_string(content_dir().join("ban-doc-giao-vien.md")).unwrap();
    done(
        &service,
        Command::EnterAdultArea {
            attested_18_plus: true,
        },
    );

    let sets = sets();
    assert_eq!(sets.len(), 10);
    let mut total = 0;
    let mut ids = BTreeSet::new();
    for (path, json) in sets {
        assert_eq!(path.extension().unwrap(), "readclue", "{path:?}");
        let provenance = &json["provenance"];
        assert_eq!(provenance["ai_generated"], true, "{path:?}");
        assert_eq!(provenance["human_review"], "all_approved", "{path:?}");
        assert_eq!(provenance["reviewed_on"], "2026-12-29", "{path:?}");
        for question in json["questions"].as_array().unwrap() {
            let stem = question["stem"].as_str().unwrap();
            assert!(review.contains(stem), "bản đọc thiếu câu: {stem}");
        }

        let text = json["document"]["text"].as_str().unwrap();
        let words = text.split_whitespace().count();
        assert!((150..=1500).contains(&words), "{path:?}: {words} từ");

        // Trình đọc chạy bộ lọc rc-core và so từng trích dẫn với bài.
        let body = run(&service, Command::ImportSet { path: path.clone() });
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

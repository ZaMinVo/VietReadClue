//! `contract_fake`: `rc-fake` qua bộ test hợp đồng. Các bản cố tình sai bên
//! dưới chứng minh bộ test bắt được lỗi.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rc_accept::contract::{Factory, Failure, Subject, check};
use rc_contract::*;
use rc_fake::{Fake, Scenario};

#[derive(Clone, Copy, PartialEq)]
enum Fault {
    None,
    /// Hai sự kiện kết thúc trong cùng một lần lấy.
    DoubleEnd,
    /// Sự kiện kết thúc thứ hai đến ở lần lấy sau.
    LateDoubleEnd,
    IgnoreCancel,
    NeverWake,
    RepeatSeq,
    NeverBusy,
}

/// Bản giả, có thể cố tình làm sai một luật.
struct Faulty {
    fake: Fake,
    fault: Fault,
    extra_seq: AtomicU64,
    late: Mutex<Vec<Event>>,
}

impl ReadClue for Faulty {
    fn submit(&self, cmd: Command) -> JobId {
        self.fake.submit(cmd)
    }

    fn cancel(&self, job: JobId) {
        if self.fault != Fault::IgnoreCancel {
            self.fake.cancel(job);
        }
    }

    fn drain_events(&self) -> Vec<Event> {
        let mut late = self.late.lock().unwrap();
        let mut out = Vec::new();
        for mut event in late.drain(..) {
            event.seq = event.seq + self.extra_seq.fetch_add(1, Ordering::SeqCst) + 1;
            out.push(event);
        }
        for mut event in self.fake.drain_events() {
            event.seq += self.extra_seq.load(Ordering::SeqCst);
            if self.fault == Fault::RepeatSeq {
                event.seq = 1;
            }
            if self.fault == Fault::NeverBusy
                && matches!(&event.body, EventBody::Failed(e) if e.kind == ErrorKind::Busy)
            {
                event.body = EventBody::Done(Reply::Unit);
            }
            let end = !matches!(event.body, EventBody::Progress(_));
            out.push(event.clone());
            if end && self.fault == Fault::DoubleEnd {
                event.seq += 1;
                self.extra_seq.fetch_add(1, Ordering::SeqCst);
                out.push(event);
            } else if end && self.fault == Fault::LateDoubleEnd {
                late.push(event);
            }
        }
        out
    }

    fn set_waker(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        if self.fault != Fault::NeverWake {
            self.fake.set_waker(wake);
        }
    }
}

struct FakeSubject(Arc<Faulty>);

impl Subject for FakeSubject {
    fn app(&self) -> Arc<dyn ReadClue> {
        self.0.clone()
    }

    fn engine(&self) -> EngineId {
        EngineId::ClaudeCode
    }

    fn submit_held(&self, cmd: Command) -> JobId {
        self.0.fake.set_scenario(Scenario::Slow {
            step: Duration::from_secs(60),
        });
        let job = self.0.submit(cmd);
        self.0.fake.set_scenario(Scenario::Succeed);
        job
    }
}

fn faulty(fault: Fault) -> Factory {
    Arc::new(move || {
        Box::new(FakeSubject(Arc::new(Faulty {
            fake: Fake::new(),
            fault,
            extra_seq: AtomicU64::new(0),
            late: Mutex::default(),
        }))) as Box<dyn Subject>
    })
}

/// Bản sai phải trượt đúng phép kiểm, với đúng lý do.
fn caught(fault: Fault, check_name: &str, reason: &str) {
    let failures = check(faulty(fault));
    assert!(
        failures
            .iter()
            .any(|f| f.check == check_name && f.message.contains(reason)),
        "{failures:#?}"
    );
}

#[test]
fn contract_fake() {
    assert_eq!(check(faulty(Fault::None)), Vec::<Failure>::new());
}

#[test]
fn contract_fake_two_end_events_are_caught() {
    let failures = check(faulty(Fault::DoubleEnd));
    let checks: HashSet<_> = failures
        .iter()
        .filter(|f| f.message.contains("có 2 sự kiện kết thúc"))
        .map(|f| f.check)
        .collect();
    assert!(checks.len() > 1, "{failures:#?}");
}

#[test]
fn contract_fake_late_second_end_event_is_caught() {
    caught(
        Fault::LateDoubleEnd,
        "cancel_of_finished_job_is_harmless",
        "có 2 sự kiện kết thúc",
    );
}

#[test]
fn contract_fake_ignored_cancel_is_caught() {
    caught(
        Fault::IgnoreCancel,
        "cancel_ends_job",
        "không kết thúc trong",
    );
}

#[test]
fn contract_fake_missing_wake_is_caught() {
    caught(
        Fault::NeverWake,
        "waker_runs_after_event_is_queued",
        "waker",
    );
}

#[test]
fn contract_fake_repeated_seq_is_caught() {
    caught(Fault::RepeatSeq, "job_ids_increase", "seq không tăng");
}

#[test]
fn contract_fake_missing_busy_is_caught() {
    caught(
        Fault::NeverBusy,
        "second_ai_job_is_busy",
        "chờ Failed(Busy)",
    );
}

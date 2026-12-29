//! Chạy thật luồng tạo câu hỏi bằng Codex. Tốn lượt dùng của tài khoản đang đăng nhập,
//! nên mọi test đều `ignored`: CI không gọi AI. Chạy tay:
//!
//! `cargo test -p rc-accept --test codex_real -- --ignored --nocapture --test-threads=1`
//!
//! Chỉ Codex: không đưa đường dẫn Claude, không bật tự tìm CLI, kho khóa là bản giả.
#![cfg(any(target_os = "macos", target_os = "linux"))]

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command as Process;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rc_ai::secrets::SecretStore;
use rc_ai::{AiFailure, AiRequest, CancelFlag, Engine};
use rc_contract::*;
use rc_service::{Engines, Service, SystemEngines};

const CODEX: &str = "/opt/homebrew/bin/codex";

/// Ba bài tự soạn, không có dữ liệu thật.
const PASSAGES: [(&str, Level, &str); 3] = [
    (
        "Vườn rau sau trường",
        Level::NhanBiet,
        "Đầu năm học, lớp 5A nhận chăm một mảnh đất nhỏ phía sau dãy phòng học. Đất ở đó cứng và nhiều sỏi vì đã bỏ không rất lâu. Thầy Bình khuyên cả lớp chưa nên gieo hạt ngay mà phải cải tạo đất trước. Trong tuần đầu, các bạn chia nhau nhặt sỏi, xới đất và nhổ cỏ dại.\n\nSang tuần thứ hai, bạn Hà đề nghị gom lá khô và vỏ rau từ bếp ăn để ủ phân. Ban đầu nhiều bạn ngại vì sợ có mùi. Thầy chỉ cách phủ một lớp đất mỏng lên mỗi lớp rác và đậy nắp thùng, nhờ vậy thùng ủ gần như không bốc mùi.\n\nĐến tháng mười, lớp gieo cải ngọt và hành lá. Mỗi tổ tưới nước một ngày, buổi sáng trước giờ vào lớp. Có lần trời mưa to, nước đọng làm một luống cải bị úng. Cả lớp đào thêm rãnh thoát nước dọc theo các luống. Cuối tháng mười một, lớp thu hoạch được hai rổ rau đầy và gửi tặng bếp ăn của trường. Bạn Nam nói điều em nhớ nhất không phải là rổ rau, mà là lúc nhìn mảnh đất sỏi đá dần trở nên tơi xốp.",
    ),
    (
        "Chiếc cầu tre",
        Level::ThongHieu,
        "Con suối chảy ngang làng Đông vốn hiền, nhưng cứ đến mùa mưa thì nước dâng cao và chảy xiết. Trẻ con trong làng muốn đến trường phải đi vòng qua con đường núi, mất gần một giờ. Ông Tư là thợ mộc đã nghỉ việc. Một buổi sáng, thấy bé Lan lấm lem bùn đất vì trượt ngã trên đường vòng, ông lặng lẽ ra bụi tre sau nhà, đứng ngắm thật lâu.\n\nÔng không nói gì với ai, chỉ bắt đầu chặt tre và ngâm xuống ao. Vợ ông hỏi, ông bảo tre chưa ngâm thì mối mọt ăn rất nhanh. Mấy tuần sau, khi ông vác những cây tre đầu tiên ra bờ suối, người làng mới hiểu. Ban đầu chỉ có hai thanh niên đến giúp. Rồi các bà mang cơm, các chú mang dây thừng, đến lũ trẻ cũng xin được chuyền lạt.\n\nCây cầu làm xong trước mùa mưa. Trưởng thôn muốn treo tấm biển ghi tên ông, nhưng ông xua tay và nói cầu là của những người đi qua nó. Từ đó, mỗi năm trước mùa lũ, cả làng lại cùng nhau kiểm tra từng nhịp cầu và thay những thanh tre đã mục.",
    ),
    (
        "Vì sao lá đổi màu",
        Level::VanDung,
        "Trong lá cây có nhiều loại chất màu, trong đó chất diệp lục là loại nhiều nhất vào mùa sinh trưởng. Diệp lục làm cho lá có màu xanh và giúp cây dùng ánh sáng mặt trời để tạo ra thức ăn từ nước và khí các-bô-níc. Vì diệp lục quá nhiều nên nó che mất những chất màu khác vốn cũng có trong lá, chẳng hạn các chất màu vàng và cam.\n\nKhi trời trở lạnh và ngày ngắn dần, nhiều loài cây bước vào giai đoạn nghỉ. Cây ngừng tạo thêm diệp lục mới, còn diệp lục cũ thì bị phân hủy. Lúc này màu vàng và cam đã có sẵn mới lộ ra. Riêng màu đỏ thì khác. Ở một số loài, chất màu đỏ được tạo ra vào cuối mùa từ lượng đường còn đọng lại trong lá. Những ngày nắng đẹp và đêm se lạnh thường giúp lá đỏ rực hơn, vì ban ngày lá làm ra nhiều đường còn ban đêm đường khó chuyển về thân.\n\nCuối cùng, cây tạo một lớp ngăn ở cuống lá. Lớp này cắt đường dẫn nước, khiến lá khô đi và rụng. Nhờ rụng lá, cây bớt mất nước trong mùa khô lạnh và để dành sức cho đợt chồi mới.",
    ),
];

struct NoKeys;

impl SecretStore for NoKeys {
    fn load(&self) -> Result<Option<SecretString>, AppError> {
        Ok(None)
    }

    fn save(&self, _: SecretString) -> Result<(), AppError> {
        unreachable!("test không lưu khóa")
    }

    fn delete(&self) -> Result<(), AppError> {
        unreachable!("test không xóa khóa")
    }
}

type Calls = Arc<Mutex<Vec<(Duration, Option<ErrorKind>)>>>;

/// Chỉ cho đi qua Codex, và ghi thời gian từng lời gọi.
struct CodexOnly {
    inner: SystemEngines,
    calls: Calls,
}

struct Timed {
    inner: Arc<dyn Engine>,
    calls: Calls,
}

impl Engine for Timed {
    fn complete(&self, req: &AiRequest, cancel: &CancelFlag) -> Result<String, AiFailure> {
        let start = Instant::now();
        let reply = self.inner.complete(req, cancel);
        let kind = match &reply {
            Err(AiFailure::App(error)) => Some(error.kind.clone()),
            _ => None,
        };
        self.calls.lock().unwrap().push((start.elapsed(), kind));
        reply
    }
}

impl Engines for CodexOnly {
    fn state(&self, id: EngineId, cancel: &CancelFlag) -> EngineState {
        assert_eq!(id, EngineId::Codex);
        self.inner.state(id, cancel)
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

    fn engine(&self, id: EngineId) -> Result<(Arc<dyn Engine>, Option<String>), AppError> {
        assert_eq!(id, EngineId::Codex);
        let (inner, model) = self.inner.engine(id)?;
        let calls = self.calls.clone();
        Ok((Arc::new(Timed { inner, calls }), model))
    }
}

/// `RC_CODEX_BIN` chỉ để chẩn đoán qua một lớp bọc. Mặc định là Codex thật.
fn codex_path() -> PathBuf {
    std::env::var_os("RC_CODEX_BIN").map_or_else(|| PathBuf::from(CODEX), PathBuf::from)
}

fn open(dir: &tempfile::TempDir) -> (Service, Calls) {
    let calls = Calls::default();
    let inner = SystemEngines::new(Arc::new(NoKeys), None, Some(codex_path()));
    let engines = CodexOnly {
        inner,
        calls: calls.clone(),
    };
    let service = Service::open(&dir.path().join("readclue.db"), Arc::new(engines)).unwrap();
    (service, calls)
}

/// Chờ sự kiện kết thúc của một việc, in tiến độ kèm mốc giây.
fn wait(service: &Service, job: JobId) -> EventBody {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(200) {
        for event in service.drain_events() {
            if event.job != job {
                continue;
            }
            match event.body {
                EventBody::Progress(progress) => {
                    println!("  {:>6.1}s {progress:?}", start.elapsed().as_secs_f64())
                }
                body => return body,
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("quá 200 giây không có sự kiện kết thúc");
}

fn done(service: &Service, cmd: Command) -> Reply {
    let job = service.submit(cmd);
    match wait(service, job) {
        EventBody::Done(reply) => reply,
        other => panic!("lệnh không xong: {other:?}"),
    }
}

/// Đồng ý rồi lưu bài, trả mã bài.
fn prepare(service: &Service, title: &str, text: &str) -> DocumentId {
    done(
        service,
        Command::EnterAdultArea {
            attested_18_plus: true,
        },
    );
    done(
        service,
        Command::RecordConsent {
            engine: EngineId::Codex,
            notice_version: CONSENT_NOTICE_VERSION,
        },
    );
    let Reply::Document(document) = done(
        service,
        Command::SaveDocument {
            title: title.into(),
            text: text.into(),
            source: SourceKind::Paste,
        },
    ) else {
        panic!("không lưu được bài");
    };
    document.id
}

#[derive(Clone)]
struct Proc {
    pid: u32,
    ppid: u32,
    pgid: u32,
    command: String,
}

/// Chỉ đọc bảng tiến trình. Dòng của chính `ps` bị bỏ.
fn processes() -> Vec<Proc> {
    let child = Process::new("/bin/ps")
        .args(["-A", "-o", "pid=,ppid=,pgid=,stat=,command="])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let ps = child.id();
    let output = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pid = fields.next()?.parse().ok()?;
            let ppid = fields.next()?.parse().ok()?;
            let pgid = fields.next()?.parse().ok()?;
            let _stat = fields.next()?;
            let command = fields.collect::<Vec<_>>().join(" ");
            (pid != ps).then_some(Proc {
                pid,
                ppid,
                pgid,
                command,
            })
        })
        .collect()
}

/// Con cháu của tiến trình test.
fn descendants() -> Vec<Proc> {
    let all = processes();
    let mut seen = BTreeSet::from([std::process::id()]);
    let mut found = Vec::new();
    loop {
        let before = found.len();
        for process in &all {
            if seen.contains(&process.ppid) && seen.insert(process.pid) {
                found.push(process.clone());
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

fn short(command: &str) -> String {
    command.chars().take(90).collect()
}

#[test]
#[ignore = "gọi Codex thật, tốn lượt dùng"]
fn codex_generates_three_passages() {
    let mut failed = Vec::new();
    for (title, level, text) in PASSAGES {
        let dir = tempfile::tempdir().unwrap();
        let (service, calls) = open(&dir);
        let document = prepare(&service, title, text);
        let Reply::Outbound(preview) = done(
            &service,
            Command::PreviewOutbound {
                document,
                engine: EngineId::Codex,
            },
        ) else {
            panic!("không xem trước được");
        };
        println!(
            "\n## {title} ({level:?}, {} từ, che {:?}, gửi tới {})",
            text.split_whitespace().count(),
            preview.masked,
            preview.provider
        );

        let start = Instant::now();
        let job = service.submit(Command::GenerateQuiz {
            document,
            engine: EngineId::Codex,
            level,
        });
        let result = wait(&service, job);
        println!("Tổng thời gian: {:.1}s", start.elapsed().as_secs_f64());
        for (i, (time, error)) in calls.lock().unwrap().iter().enumerate() {
            println!(
                "Lời gọi {}: {:.1}s, lỗi: {error:?}",
                i + 1,
                time.as_secs_f64()
            );
        }
        match result {
            EventBody::Done(Reply::Generated(generated)) => {
                println!(
                    "Qua lọc: {}; bị loại: {:?}",
                    generated.kept, generated.dropped
                );
                let Reply::SetForReview(set) =
                    done(&service, Command::GetSetForReview { id: generated.set })
                else {
                    panic!("không đọc được bộ nháp");
                };
                for item in set.questions {
                    let question = item.content;
                    println!("- [{:?}] {}", question.kind, question.stem);
                    for option in &question.options {
                        let mark = if option.id == question.correct {
                            "*"
                        } else {
                            " "
                        };
                        println!("    {mark} {}", option.text);
                    }
                    for span in &question.evidence {
                        println!(
                            "    căn cứ: {}",
                            &text[span.start as usize..span.end as usize]
                        );
                    }
                    println!("    giải thích: {}", question.explanation);
                }
            }
            other => {
                println!("LỖI: {other:?}");
                failed.push(format!("{title}: {other:?}"));
            }
        }
        let left = descendants();
        println!("Tiến trình con còn lại: {}", left.len());
        assert!(left.is_empty(), "còn tiến trình con sau khi tạo xong");
    }
    assert_eq!(failed, Vec::<String>::new());
}

#[test]
#[ignore = "gọi Codex thật, tốn lượt dùng"]
fn codex_cancel_leaves_no_child() {
    let dir = tempfile::tempdir().unwrap();
    let (service, _calls) = open(&dir);
    let (title, level, text) = PASSAGES[0];
    let document = prepare(&service, title, text);
    let job = service.submit(Command::GenerateQuiz {
        document,
        engine: EngineId::Codex,
        level,
    });

    // Chờ tới lời gọi `codex exec` (sau hai bước kiểm phiên bản và đăng nhập).
    let start = Instant::now();
    while !descendants().iter().any(|p| p.command.contains(" exec ")) {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "không thấy codex exec"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_secs(6));
    let running = descendants();
    assert!(
        running.iter().any(|p| p.command.contains(" exec ")),
        "codex đã xong trước khi hủy"
    );
    println!("Trước khi hủy: {} tiến trình", running.len());
    for p in &running {
        println!("  pid {} pgid {} {}", p.pid, p.pgid, short(&p.command));
    }
    let pids: BTreeSet<_> = running.iter().map(|p| p.pid).collect();
    let groups: BTreeSet<_> = running.iter().map(|p| p.pgid).collect();

    let cancelled = Instant::now();
    service.cancel(job);
    let event = wait(&service, job);
    assert!(matches!(event, EventBody::Cancelled), "{event:?}");
    loop {
        // Tính cả cháu đã bị chuyển cha: so theo PID và nhóm tiến trình đã ghi.
        let left: Vec<_> = processes()
            .into_iter()
            .filter(|p| pids.contains(&p.pid) || groups.contains(&p.pgid))
            .collect();
        if left.is_empty() {
            break;
        }
        assert!(
            cancelled.elapsed() < Duration::from_secs(2),
            "còn tiến trình: {:?}",
            left.iter()
                .map(|p| (p.pid, short(&p.command)))
                .collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    println!(
        "Sạch tiến trình sau {:.2}s; còn con cháu: {}",
        cancelled.elapsed().as_secs_f64(),
        descendants().len()
    );
    assert!(descendants().is_empty());
}

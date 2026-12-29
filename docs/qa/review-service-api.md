# Review rc-service (store, hàng đợi) và rc-ai/api.rs

- Commit được review: `6ef80ce`. Số dòng theo commit này.
- Người review: Rigel, 29/12/2026.
- Đối chiếu: `openspec/changes/add-readclue-mvp/design.md` mục 2 và 4, `specs/`.
- Không tham khảo VietReadClue. Không sửa mã. Không đụng Keychain thật, không gọi AI thật.

## Kết quả lệnh

- `cargo test -p rc-service -p rc-ai` tại `6ef80ce`: exit 0, 41 test đạt, 0 lỗi.
- 7 test tái hiện tạm (phụ lục), chạy trên bản sao `git archive 6ef80ce`: exit 0. Test chỉ in hành vi thực tế, "đạt" không có nghĩa hành vi đúng.

HEAD lúc ghi file là `99cfa57` (nối `rc-app` với lõi thật), và Lin đang sửa `rc-service/src/lib.rs`, `system.rs`, `rc-ai/src/cli/` chưa commit. Lúc review lần đầu, `store.rs`, `api.rs`, `adult/mod.rs` không đổi so với `6ef80ce`; phần đổi ở `lib.rs` lúc xem chỉ là dòng export. Số dòng trong `lib.rs` và `system.rs` có thể đã lệch.

Chạy lại trên `6e82d5a` cùng ngày: cả 7 test ở phụ lục A in cùng hành vi, phụ lục B vẫn 1 đạt 1 đỏ. Từ `6ef80ce` tới `6e82d5a`, `store.rs` chỉ đổi chỗ khai báo hằng số, nên số dòng phía dưới lùi 1.

## Lỗi

"Đã chạy" là đã tái hiện bằng test. "Đọc mã" là chưa chạy.

### 1. CAO: rời khu người lớn, AI đám mây vẫn tiếp tục được gọi (đã chạy, R2)

- Vị trí: `crates/rc-service/src/lib.rs:515-517` (chỉ đặt `adult = false`), `lib.rs:398-450` (việc đang chạy không kiểm lại).
- Tái hiện: bấm "Tạo câu hỏi", trong lúc đang chạy bấm "Rời khu người lớn".
- Mong đợi (harness-access, "Màn hình học sinh SHALL NOT dùng tài khoản đám mây"): việc bị hủy, không còn lần gọi nào.
- Thực tế: lúc rời mới có 1 lần gọi; sau đó tổng thành 3, việc kết thúc `Done`, bản nháp được lưu.

### 2. CAO: thông báo đồng ý không nói lưu 30 ngày, không nói có mô hình dự phòng (đọc mã)

- Vị trí: `crates/rc-app/src/adult/mod.rs:403-415`; `crates/rc-ai/src/api.rs:181` bật `"fallbacks": "default"`.
- Tái hiện: vào khu người lớn, chọn engine khóa API, xem thẻ "2. Đồng ý gửi bài".
- Mong đợi (theo phiếu giao): nói dữ liệu gửi API được giữ 30 ngày và câu trả lời có thể đến từ mô hình dự phòng.
- Thực tế: chỉ có "Cần xác nhận đồng ý trước khi tạo câu hỏi." và "Tôi đồng ý gửi văn bản này tới nhà cung cấp AI đã chọn". Cả hai ý đều không có. Câu chữ cũng không nêu tên nhà cung cấp.

### 3. TRUNG BÌNH: rút đồng ý giữa chừng không dừng việc đang gửi (đã chạy, R1)

- Vị trí: `lib.rs:409` đọc đồng ý một lần trước khi mở luồng; `lib.rs:428`.
- Tái hiện: bấm "Tạo câu hỏi", trong lúc chạy bấm "Thu hồi đồng ý".
- Mong đợi (harness-access, "Chưa đồng ý thì SHALL NOT gửi"): không gửi thêm.
- Thực tế: sau khi rút vẫn gọi thêm 2 lần (tổng 3), bản nháp được lưu. Kịch bản spec "lần tạo kế tiếp phải hỏi lại" thì đạt.

### 4. TRUNG BÌNH: xem trước chỉ hiện 240 ký tự và không bắt buộc (đọc mã)

- Vị trí: `adult/mod.rs:390` (`take(240)`), `adult/mod.rs:405-415` (nút đồng ý không phụ thuộc bản xem trước).
- Tái hiện: lưu bài 1000 từ, có thể bỏ qua "Xem trước nội dung gửi" và ghi nhận đồng ý luôn; nếu bấm xem thì chỉ thấy 240 ký tự đầu, không có dấu hiệu bị cắt.
- Mong đợi (harness-access, "cho xem đúng phần chữ sẽ gửi"): xem được toàn bộ phần sẽ gửi trước khi đồng ý.

### 5. TRUNG BÌNH: `notice_version` được lưu nhưng không bao giờ kiểm (đã chạy, R3)

- Vị trí: `crates/rc-service/src/store.rs:431-438` (`SELECT engine FROM consent`), `store.rs:440-447`.
- Tái hiện: `RecordConsent { notice_version: 0 }` rồi `GenerateQuiz`.
- Mong đợi: phiên bản thông báo cũ thì trả `ConsentRequired`.
- Thực tế: `Done`, 3 lần gọi. Sửa lỗi 2 mà không sửa lỗi này thì người đã đồng ý sẽ không được hỏi lại.

### 6. TRUNG BÌNH: nhập lại file cũ đưa câu đã bỏ trở lại cho học sinh (đã chạy, R5 và `reimport_old_file_after_reject`). Giao Lin

- Vị trí: `store.rs:665-678` (vòng tìm bộ trùng), `store.rs:709-724` (`same_content` loại câu `rejected` trước khi so).
- Tái hiện: duyệt đủ 5 câu, xuất file; làm 1 câu; người lớn bỏ 1 câu; nhập lại chính file đó.
- Mong đợi (spec "Nhập lại"; Ada chốt 29/12): không tạo bộ mới, câu đã bỏ vẫn bỏ, lịch sử giữ nguyên. Trạng thái duyệt không tính là khác nội dung.
- Thực tế: có 2 bộ, đều `AdultApproved`; bộ mới 5/5 chứa câu đã bỏ. `same_content` so 4 câu còn lại với 5 câu trong file nên coi là khác.
- Hướng sửa (Ada): coi là cùng bộ nếu file khớp **tất cả** câu đã lưu, **hoặc** khớp các câu chưa bị bỏ (file xuất lại sau khi bỏ câu). `approve()` giữ nguyên vì chỉ đổi câu `pending`.
- Test: phụ lục B. `reimport_old_file_after_reject` đang **đỏ** (`left: 2, right: 1` số bộ). `reimport_file_exported_after_reject` đang **đạt** và phải giữ đạt sau khi sửa.
- Chưa đổi: câu bị người lớn **sửa** rồi nhập lại file cũ là nội dung khác. Đã chạy (sửa phần giải thích, rời khu người lớn, nhập lại): học sinh thấy 1 bộ `AdultApproved` 5/5 là bản trước khi sửa. Bản đang sửa vẫn là nháp.

### 7. TRUNG BÌNH: mô hình dự phòng trả lời nhưng vẫn ghi `claude-opus-5-6` (đọc mã)

- Vị trí: `api.rs:146-152` (bỏ tên mô hình trong phản hồi), `system.rs:99` (`Some(MODEL.into())`).
- Tái hiện: máy chủ giả trả phản hồi có khối `fallback` và `model` khác; tạo, duyệt, xuất; xem `provenance.model`.
- Mong đợi: ghi mô hình thật sự đã trả lời.
- Thực tế: `Engine::complete` chỉ trả chuỗi chữ, nên CSDL và file `.readclue` luôn ghi `claude-opus-5-6`.

### 8. THẤP: học sinh nhập file cũ làm bộ nháp thành đã duyệt (đã chạy, R6)

- Vị trí: `store.rs:675`, `store.rs:727-741`. `ImportSet` không yêu cầu khu người lớn.
- Tái hiện: duyệt, xuất; người lớn bấm "Sửa" một câu rồi lưu (câu về `pending`, bộ thành nháp); rời khu người lớn (học sinh thấy 0 bộ); nhập file đã xuất.
- Mong đợi: trạng thái chờ duyệt do người lớn đặt được giữ.
- Thực tế: bộ hiện lại, `AdultApproved`, 5/5. Chỉ xảy ra khi nội dung lưu trùng hệt file.

### 9. THẤP: hủy lưu khóa hoặc đăng xuất nhưng thao tác vẫn có hiệu lực (đã chạy, R4 cho lưu khóa)

- Vị trí: `lib.rs:343-350`.
- Tái hiện: gửi `SetApiKey`, gọi `cancel` khi việc đã bắt đầu.
- Mong đợi (design mục 2: job bị hủy không để lại dữ liệu dở dang): khóa không được lưu, hoặc trả `Done`.
- Thực tế: sự kiện `Cancelled`, khóa vẫn được lưu. `SignOut` cùng cấu trúc (đọc mã).

### 10. THẤP: ô đồng ý và bản xem trước không đặt lại khi đổi engine hoặc bài (đọc mã)

- Vị trí: `adult/mod.rs:276`, `:350`, `:406`; chỉ đặt lại ở `on_left` và nút thu hồi.
- Tái hiện: tick ô đồng ý ở Claude Code, chuyển sang khóa API: ô vẫn tick, bản xem trước vẫn là của lựa chọn cũ.
- Mong đợi: đồng ý theo từng nhà cung cấp phải được tick lại.

### 11. THẤP: xóa dữ liệu học sinh còn để lại byte trong file CSDL (đã chạy, R7)

- Vị trí: `store.rs:339` (không bật `secure_delete`), `store.rs:1008-1016`.
- Tái hiện: làm bài, "Xóa dữ liệu học sinh", tìm ID phiên cũ trong file `.db`.
- Mong đợi: không còn.
- Thực tế: vẫn còn. Truy vấn thì không thấy. Test chỉ chứng minh còn ID phiên, chưa chứng minh khôi phục được câu trả lời.

## Đã xem, không thấy lỗi

- Khóa và nội dung bài trong lỗi/log: `AppError` chỉ có `kind` và `retryable`; lỗi SQLite và thư viện kho khóa bị bỏ nội dung; header khóa đặt `sensitive`; không tìm thấy `println!`, `dbg!`, `log::` ngoài `rc-accept`.
- Ghi dữ liệu: các thao tác nhiều bảng nằm trong giao dịch; tạo schema trong `BEGIN IMMEDIATE`; xuất file qua file tạm rồi đổi tên; test đóng cưỡng bức hiện có đạt.
- Xóa dữ liệu học sinh: xóa đủ `attempt`, `review_item`, `report`, `session`, `session_question` ở mức truy vấn.
- `DeleteDocument` xóa cả bài làm và không cần khu người lớn: đúng hợp đồng (`rc-contract`, "xóa cả bộ câu hỏi và bài làm"). Ghi lại để biết.

## Chưa chắc, chưa kiểm

- Con số "giữ 30 ngày" lấy từ phiếu giao, chưa đối chiếu với điều khoản hiện hành của Anthropic.
- Lỗi 2, 4, 7, 10 chưa bấm trên app thật.
- `api.rs:198`: hủy chỉ bỏ rơi luồng HTTP; yêu cầu có thể vẫn được gửi xong và bị tính phí tới khi hết hạn (đọc mã).
- `api.rs:100`: `proxy(None)` bỏ qua proxy hệ thống; mạng trường bắt dùng proxy có thể không gọi được (đọc mã).
- Chưa review `rc-ai/src/cli/`, `mask.rs` theo hướng tấn công, và phần `lib.rs`/`system.rs` Lin đang sửa.

## Phụ lục A: test tái hiện

Chép thành `crates/rc-service/tests/zz_review.rs` trên bản sao của `6ef80ce`, chạy
`cargo test -p rc-service --test zz_review -- --nocapture --test-threads=1`.

```rust
mod support;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};
use rc_ai::{AiFailure, AiRequest, CancelFlag, Engine};
use rc_contract::*;
use rc_service::{Engines, Service};
use support::*;

#[derive(Default)]
struct Gate { calls: AtomicU32, open: AtomicBool }
struct Gated(Arc<Gate>);
impl Engine for Gated {
    fn complete(&self, r: &AiRequest, c: &CancelFlag) -> Result<String, AiFailure> {
        self.0.calls.fetch_add(1, SeqCst);
        while !self.0.open.load(SeqCst) { std::thread::sleep(Duration::from_millis(2)); }
        ScriptedEngine.complete(r, c)
    }
}
#[derive(Default)]
struct E { gate: Arc<Gate>, keys: AtomicU32, slow_key: AtomicBool, started: AtomicBool }
impl Engines for E {
    fn state(&self, _: EngineId, _: &CancelFlag) -> EngineState { EngineState::Ready }
    fn sign_in(&self, _: EngineId, _: &CancelFlag, _: &mut dyn FnMut(SignInPrompt)) -> Result<(), AiFailure> { Ok(()) }
    fn sign_out(&self, _: EngineId) -> Result<(), AppError> { Ok(()) }
    fn set_api_key(&self, _: EngineId, _: SecretString) -> Result<(), AppError> {
        self.started.store(true, SeqCst);
        std::thread::sleep(Duration::from_millis(100));
        self.keys.fetch_add(1, SeqCst);
        Ok(())
    }
    fn engine(&self, _: EngineId) -> Result<(Arc<dyn Engine>, Option<String>), AppError> {
        Ok((Arc::new(Gated(self.gate.clone())), None))
    }
}
fn wait(s: &Service, job: JobId) -> EventBody {
    let t = Instant::now();
    loop {
        for e in s.drain_events() { if e.job == job && !matches!(e.body, EventBody::Progress(_)) { return e.body; } }
        assert!(t.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(2));
    }
}
fn run(s: &Service, c: Command) -> EventBody { let j = s.submit(c); wait(s, j) }
fn setup(db: &std::path::Path, notice: u32) -> (Service, Arc<E>, DocumentId) {
    let e = Arc::new(E::default());
    let s = Service::open(db, e.clone()).unwrap();
    run(&s, Command::EnterAdultArea { attested_18_plus: true });
    run(&s, Command::RecordConsent { engine: EngineId::ClaudeCode, notice_version: notice });
    let text = (0..160).map(|i| format!("chữ{i}.")).collect::<Vec<_>>().join(" ");
    let EventBody::Done(Reply::Document(d)) = run(&s, Command::SaveDocument { title: "Bài".into(), text, source: SourceKind::Paste }) else { panic!() };
    (s, e, d.id)
}
fn during(label: &str, cmd: Command) {
    let dir = tempfile::tempdir().unwrap();
    let (s, e, d) = setup(&dir.path().join("a.db"), 1);
    let job = s.submit(Command::GenerateQuiz { document: d, engine: EngineId::ClaudeCode, level: Level::NhanBiet });
    while e.gate.calls.load(SeqCst) == 0 { std::thread::sleep(Duration::from_millis(2)); }
    let r = run(&s, cmd);
    let before = e.gate.calls.load(SeqCst);
    e.gate.open.store(true, SeqCst);
    let end = wait(&s, job);
    println!("{label}: cmd={r:?} calls_before={before} calls_total={} done={}", e.gate.calls.load(SeqCst), matches!(end, EventBody::Done(_)));
}
#[test] fn r1_revoke_during_generate() { during("R1 revoke", Command::RevokeConsent { engine: EngineId::ClaudeCode }); }
#[test] fn r2_leave_during_generate() { during("R2 leave", Command::LeaveAdultArea); }
#[test] fn r3_notice_zero() {
    let dir = tempfile::tempdir().unwrap();
    let (s, e, d) = setup(&dir.path().join("a.db"), 0);
    e.gate.open.store(true, SeqCst);
    let r = run(&s, Command::GenerateQuiz { document: d, engine: EngineId::ClaudeCode, level: Level::NhanBiet });
    println!("R3 notice0 done={} calls={}", matches!(r, EventBody::Done(_)), e.gate.calls.load(SeqCst));
}
#[test] fn r4_cancel_set_key() {
    let dir = tempfile::tempdir().unwrap();
    let (s, e, _) = setup(&dir.path().join("a.db"), 1);
    let j = s.submit(Command::SetApiKey { engine: EngineId::ApiKeyAnthropic, key: SecretString::from("test-not-a-key".to_owned()) });
    while !e.started.load(SeqCst) { std::thread::sleep(Duration::from_millis(2)); }
    s.cancel(j);
    let ev = wait(&s, j);
    std::thread::sleep(Duration::from_millis(300));
    println!("R4 event={ev:?} keys_saved={}", e.keys.load(SeqCst));
}
#[test] fn r5_reimport_after_reject() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(&dir.path().join("a.db"));
    let (_, set) = app.draft();
    app.approve_all(set);
    let path = dir.path().join("b.readclue");
    app.done(Command::ExportSet { id: set, path: path.clone() });
    let q = app.review_set(set).questions[0].id;
    app.done(Command::ReviewQuestion { id: q, decision: Decision::Reject });
    app.done(Command::LeaveAdultArea);
    app.done(Command::ImportSet { path });
    for x in app.sets() { println!("R5 set origin={:?} approved={}/{}", x.origin, x.approved, x.questions); }
}
#[test] fn r6_student_import_approves_draft() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(&dir.path().join("a.db"));
    let (_, set) = app.draft();
    app.approve_all(set);
    let path = dir.path().join("b.readclue");
    app.done(Command::ExportSet { id: set, path: path.clone() });
    let item = app.review_set(set).questions[0].clone();
    app.done(Command::ReviewQuestion { id: item.id, decision: Decision::Edit(item.content) });
    app.done(Command::LeaveAdultArea);
    println!("R6 before={:?}", app.sets().len());
    app.done(Command::ImportSet { path });
    for x in app.sets() { println!("R6 after origin={:?} approved={}/{}", x.origin, x.approved, x.questions); }
}
#[test] fn r7_delete_student_data_and_document() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("a.db");
    let app = App::open(&db);
    let (doc, set) = app.draft();
    app.approve_all(set);
    let v = app.practice(set);
    app.answer(v.id, &v.questions[0], false);
    app.done(Command::ReportQuestion { id: v.questions[1].id, reason: ReportReason::WrongAnswer });
    let sid = v.id.0.to_string();
    app.done(Command::DeleteStudentData);
    let bytes = std::fs::read(&db).unwrap();
    println!("R7 session id still in file={}", bytes.windows(sid.len()).any(|w| w == sid.as_bytes()));
    let v = app.practice(set);
    app.answer(v.id, &v.questions[0], false);
    app.done(Command::LeaveAdultArea);
    app.done(Command::DeleteDocument { id: doc.id });
    println!("R7 after student DeleteDocument: sets={} answered={}", app.sets().len(), app.analytics().answered);
}
```

## Phụ lục B: test cho lỗi 6

Chép thành `crates/rc-service/tests/zz_reimport.rs` trên bản sao của `6ef80ce`, chạy
`cargo test -p rc-service --test zz_reimport -- --test-threads=1`. Kết quả hiện tại: exit 101, 1 đạt, 1 đỏ.

```rust
mod support;
use rc_contract::*;
use support::*;

/// Duyệt 5 câu, làm 1 câu, rồi trả về (app, dir, set, file cũ N câu, câu sẽ bỏ).
fn prepared() -> (App, tempfile::TempDir, SetId, std::path::PathBuf, QuestionId) {
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(&dir.path().join("a.db"));
    let (_, set) = app.draft();
    app.approve_all(set);
    let old = dir.path().join("cu.readclue");
    app.done(Command::ExportSet { id: set, path: old.clone() });
    let s = app.practice(set);
    app.answer(s.id, &s.questions[0], false);
    let q = app.review_set(set).questions[4].id;
    (app, dir, set, old, q)
}

fn check(app: &App, set: SetId, q: QuestionId) {
    let sets = app.sets();
    assert_eq!(sets.len(), 1, "không được tạo bộ mới");
    assert_eq!(sets[0].id, set);
    let item = app.review_set(set).questions.into_iter().find(|i| i.id == q).unwrap();
    assert_eq!(item.status, ReviewStatus::Rejected, "câu đã bỏ vẫn bỏ");
    assert_eq!(app.analytics().answered, 1, "lịch sử giữ nguyên");
}

#[test]
fn reimport_old_file_after_reject() {
    let (app, _dir, set, old, q) = prepared();
    app.done(Command::ReviewQuestion { id: q, decision: Decision::Reject });
    app.done(Command::ImportSet { path: old });
    check(&app, set, q);
}

#[test]
fn reimport_file_exported_after_reject() {
    let (app, dir, set, _old, q) = prepared();
    app.done(Command::ReviewQuestion { id: q, decision: Decision::Reject });
    let new = dir.path().join("moi.readclue");
    app.done(Command::ExportSet { id: set, path: new.clone() });
    app.done(Command::ImportSet { path: new });
    check(&app, set, q);
}
```

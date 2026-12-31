//! Test hành vi đỏ trước → xanh sau cho 2 lỗi giao diện sau PR #10:
//! (a) Thay hết nội dung ảnh bằng văn bản dán rồi kiểm tra phải đổi nguồn về Paste và bỏ lời nhắc OCR.
//! (b) Kéo thả PDF/ảnh khi đang có bản nháp phải hỏi xác nhận trước khi ghi đè.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_app::app::{ReadClueApp, Tab};
use rc_contract::*;

struct TestBackend {
    next_job: Mutex<u64>,
    seq: Mutex<u64>,
    events: Mutex<Vec<Event>>,
    submitted: Mutex<Vec<Command>>,
}

impl Default for TestBackend {
    fn default() -> Self {
        Self {
            next_job: Mutex::new(0),
            seq: Mutex::new(0),
            events: Mutex::new(Vec::new()),
            submitted: Mutex::new(Vec::new()),
        }
    }
}

impl TestBackend {
    fn push(&self, job: JobId, body: EventBody) {
        let mut seq = self.seq.lock().unwrap();
        *seq += 1;
        self.events.lock().unwrap().push(Event {
            job,
            seq: *seq,
            body,
        });
    }

    fn count_submitted(&self, pred: impl Fn(&Command) -> bool) -> usize {
        self.submitted
            .lock()
            .unwrap()
            .iter()
            .filter(|c| pred(c))
            .count()
    }
}

impl ReadClue for TestBackend {
    fn submit(&self, cmd: Command) -> JobId {
        let mut nj = self.next_job.lock().unwrap();
        *nj += 1;
        let job = JobId(*nj);
        drop(nj);

        self.submitted.lock().unwrap().push(cmd.clone());

        match cmd {
            Command::ListSets => {
                self.push(job, EventBody::Done(Reply::Sets(Vec::new())));
            }
            Command::ListDocuments => {
                self.push(job, EventBody::Done(Reply::Documents(Vec::new())));
            }
            Command::ImportFile { path } => {
                self.push(
                    job,
                    EventBody::Done(Reply::Draft(Draft {
                        title: path
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        text: "Nội dung nhận dạng từ ảnh mẫu chụp trang sách.".to_owned(),
                        words: 9,
                        source: SourceKind::Image,
                        warnings: vec![DraftWarning::OcrNeedsCheck],
                    })),
                );
            }
            Command::ImportText { title, text } => {
                let words = text.split_whitespace().count() as u32;
                self.push(
                    job,
                    EventBody::Done(Reply::Draft(Draft {
                        title,
                        text,
                        words,
                        source: SourceKind::Paste,
                        warnings: Vec::new(),
                    })),
                );
            }
            Command::SaveDocument {
                title,
                text,
                source,
            } => {
                self.push(
                    job,
                    EventBody::Done(Reply::Document(Document {
                        id: DocumentId(Uuid::from_u128(100)),
                        title,
                        text,
                        source,
                    })),
                );
            }
            _ => {
                self.push(job, EventBody::Done(Reply::Unit));
            }
        }
        job
    }

    fn cancel(&self, _job: JobId) {}

    fn drain_events(&self) -> Vec<Event> {
        std::mem::take(&mut *self.events.lock().unwrap())
    }

    fn set_waker(&self, _wake: Arc<dyn Fn() + Send + Sync>) {}
}

#[derive(Debug)]
struct TestDroppedFile(PathBuf);

impl egui::DroppedFile for TestDroppedFile {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(Vec::new())
    }
}

fn open_import_tab(backend: Arc<TestBackend>) -> Harness<'static, ReadClueApp> {
    let mut app = ReadClueApp::new(backend);
    app.active_tab = Tab::Import;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 1200.0))
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), app);
    harness.run();
    harness
}

#[test]
fn replacing_image_text_with_pasted_text_resets_source_and_ocr_warning() {
    let backend = Arc::new(TestBackend::default());
    let mut harness = open_import_tab(backend);

    // 1. Nhập ảnh -> nguồn là Image và có lời nhắc OCR.
    harness.state_mut().import.file_path = "/tmp/anh-ocr.png".to_owned();
    harness.run();
    harness.get_by_label("Nhập từ tệp").click();
    harness.run();

    assert_eq!(harness.state().import.source, SourceKind::Image);
    assert!(
        harness
            .state()
            .import
            .warnings
            .contains(&DraftWarning::OcrNeedsCheck)
    );

    // 2. Thay hết bằng văn bản dán khác rồi kiểm tra bản nháp.
    harness.state_mut().import.text =
        "Hôm nay trời nắng đẹp, em đi dạo công viên cùng gia đình.".to_owned();
    harness.run();
    harness.get_by_label("Kiểm tra bản nháp").click();
    harness.run();

    assert_eq!(
        harness.state().import.source,
        SourceKind::Paste,
        "thay hết nội dung ảnh bằng văn bản dán rồi kiểm tra thì nguồn phải về Paste"
    );
    assert!(
        !harness
            .state()
            .import
            .warnings
            .contains(&DraftWarning::OcrNeedsCheck),
        "thay hết nội dung ảnh bằng văn bản dán rồi kiểm tra thì không được còn lời nhắc OCR"
    );
}

#[test]
fn minor_edit_to_image_text_keeps_source_and_ocr_warning() {
    let backend = Arc::new(TestBackend::default());
    let mut harness = open_import_tab(backend);

    harness.state_mut().import.file_path = "/tmp/anh-ocr.png".to_owned();
    harness.run();
    harness.get_by_label("Nhập từ tệp").click();
    harness.run();

    // Chỉ sửa một lỗi chính tả OCR.
    harness.state_mut().import.text = "Nội dung nhận dạng từ ảnh mẫu chụp trang vở.".to_owned();
    harness.run();
    harness.get_by_label("Kiểm tra bản nháp").click();
    harness.run();

    assert_eq!(
        harness.state().import.source,
        SourceKind::Image,
        "chỉ sửa lỗi chính tả trên bài nhập từ ảnh vẫn phải giữ nguồn Image"
    );
    assert!(
        harness
            .state()
            .import
            .warnings
            .contains(&DraftWarning::OcrNeedsCheck),
        "chỉ sửa lỗi chính tả trên bài nhập từ ảnh vẫn phải giữ lời nhắc OCR"
    );
}

#[test]
fn clearing_image_text_then_pasting_overlapping_text_resets_source_and_ocr_warning() {
    let backend = Arc::new(TestBackend::default());
    let mut harness = open_import_tab(backend);

    harness.state_mut().import.file_path = "/tmp/anh-ocr.png".to_owned();
    harness.run();
    harness.get_by_label("Nhập từ tệp").click();
    harness.run();

    // Xóa sạch ô nội dung (qua 1 khung hình trống), sau đó dán văn bản mới.
    harness.state_mut().import.text.clear();
    harness.run();
    harness.state_mut().import.text =
        "Nội dung nhận dạng từ ảnh mẫu chụp trang sách nhưng dán mới.".to_owned();
    harness.run();
    harness.get_by_label("Kiểm tra bản nháp").click();
    harness.run();

    assert_eq!(
        harness.state().import.source,
        SourceKind::Paste,
        "sau khi xóa sạch nội dung ảnh rồi dán chữ mới, kiểm tra phải đổi nguồn về Paste"
    );
    assert!(
        !harness
            .state()
            .import
            .warnings
            .contains(&DraftWarning::OcrNeedsCheck),
        "sau khi xóa sạch nội dung ảnh rồi dán chữ mới, kiểm tra phải bỏ lời nhắc OCR"
    );
}

#[test]
fn dropping_file_with_existing_draft_asks_confirmation_and_cancel_preserves_draft() {
    let backend = Arc::new(TestBackend::default());
    let mut harness = open_import_tab(backend.clone());

    let draft_title = "Bản nháp đang soạn";
    let draft_text = "Nội dung học sinh đang gõ dở cần được bảo vệ.";
    harness.state_mut().import.title = draft_title.to_owned();
    harness.state_mut().import.text = draft_text.to_owned();
    harness.run();

    let path = PathBuf::from("/tmp/tai-lieu-moi.pdf");
    harness
        .input_mut()
        .dropped_files
        .push(Arc::new(TestDroppedFile(path.clone())));
    harness.run();

    // Chưa được gửi lệnh nhập ngay khi chưa xác nhận.
    assert_eq!(
        backend.count_submitted(|c| matches!(c, Command::ImportFile { .. })),
        0,
        "kéo thả PDF/ảnh khi đang có bản nháp không được ghi đè ngay mà phải hỏi xác nhận"
    );
    assert!(
        harness.query_by_label_contains("Ghi đè bản nháp").is_some(),
        "phải hiện nút xác nhận ghi đè bản nháp"
    );

    // Chọn Hủy -> bản nháp giữ nguyên, không gửi lệnh nhập tệp.
    harness.get_by_label("Hủy").click();
    harness.run();

    assert_eq!(
        backend.count_submitted(|c| matches!(c, Command::ImportFile { .. })),
        0,
        "chọn Hủy thì không được gửi Command::ImportFile"
    );
    assert_eq!(harness.state().import.title, draft_title);
    assert_eq!(harness.state().import.text, draft_text);
    assert!(
        harness.query_by_label_contains("Ghi đè bản nháp").is_none(),
        "hủy xong phải đóng khung hỏi xác nhận"
    );
}

#[test]
fn dropping_file_with_existing_draft_imports_when_confirmed() {
    let backend = Arc::new(TestBackend::default());
    let mut harness = open_import_tab(backend.clone());

    harness.state_mut().import.title = "Bản nháp cũ".to_owned();
    harness.state_mut().import.text = "Nội dung cũ.".to_owned();
    harness.run();

    let path = PathBuf::from("/tmp/tai-lieu-moi.png");
    harness
        .input_mut()
        .dropped_files
        .push(Arc::new(TestDroppedFile(path.clone())));
    harness.run();

    assert_eq!(
        backend.count_submitted(|c| matches!(c, Command::ImportFile { .. })),
        0
    );

    harness.get_by_label("Ghi đè bản nháp").click();
    harness.run();

    assert_eq!(
        backend.count_submitted(|c| matches!(c, Command::ImportFile { path: p } if p == &path)),
        1,
        "xác nhận ghi đè phải gửi Command::ImportFile cho đúng tệp vừa kéo thả"
    );
    assert_eq!(harness.state().import.title, "tai-lieu-moi");
    assert_eq!(harness.state().import.source, SourceKind::Image);
}

// ---------- 4 ca Bảo QA bổ sung sau 517f1b9 ----------

#[test]
fn saving_directly_after_replacing_image_text_saves_as_paste() {
    let backend = Arc::new(TestBackend::default());
    let mut harness = open_import_tab(backend.clone());

    harness.state_mut().import.file_path = "/tmp/anh-ocr.png".to_owned();
    harness.run();
    harness.get_by_label("Nhập từ tệp").click();
    harness.run();
    assert_eq!(harness.state().import.source, SourceKind::Image);

    // Dán đè rồi bấm "Lưu bài đọc" ngay, KHÔNG bấm "Kiểm tra bản nháp".
    harness.state_mut().import.text =
        "Hôm nay trời nắng đẹp, em đi dạo công viên cùng gia đình.".to_owned();
    harness.run();
    harness.get_by_label("Lưu bài đọc").click();
    harness.run();

    assert_eq!(
        backend.count_submitted(|c| matches!(
            c,
            Command::SaveDocument {
                source: SourceKind::Paste,
                ..
            }
        )),
        1,
        "dán đè rồi bấm Lưu ngay phải gửi source=SourceKind::Paste"
    );
    assert_eq!(harness.state().import.source, SourceKind::Paste);
}

#[test]
fn replacing_short_ocr_with_long_pasted_text_containing_origin_words_resets_source() {
    let backend = Arc::new(TestBackend::default());
    let mut harness = open_import_tab(backend);

    harness.state_mut().import.file_path = "/tmp/anh-ngan.png".to_owned();
    harness.run();
    harness.get_by_label("Nhập từ tệp").click();
    harness.run();
    assert_eq!(harness.state().import.source, SourceKind::Image);

    // Văn bản dán mới 45 từ có chứa lại hết 9 từ của bản OCR gốc.
    let pasted = "Nội dung nhận dạng từ ảnh mẫu chụp trang sách \
        đã được thay thế hoàn toàn bằng một đoạn văn dài hơn rất nhiều \
        kể về chuyến tham quan bảo tàng lịch sử của lớp em vào cuối tuần trước \
        với nhiều kỷ niệm đáng nhớ và bổ ích cho việc học.";
    assert!(pasted.split_whitespace().count() >= 40);

    harness.state_mut().import.text = pasted.to_owned();
    harness.run();
    harness.get_by_label("Kiểm tra bản nháp").click();
    harness.run();

    assert_eq!(
        harness.state().import.source,
        SourceKind::Paste,
        "dán đè bài dài chứa lại từ của bản OCR ngắn phải đổi nguồn về Paste"
    );
    assert!(
        !harness
            .state()
            .import
            .warnings
            .contains(&DraftWarning::OcrNeedsCheck),
        "không được giữ lời nhắc OCR khi phần lớn từ hiện tại không phải của bản OCR gốc"
    );
}

#[test]
fn fixing_diacritics_across_entire_ocr_text_keeps_source_and_ocr_warning() {
    let backend = Arc::new(TestBackend::default());
    let mut harness = open_import_tab(backend);

    harness.state_mut().import.file_path = "/tmp/anh-khong-dau.png".to_owned();
    harness.run();
    harness.get_by_label("Nhập từ tệp").click();
    harness.run();
    assert_eq!(harness.state().import.source, SourceKind::Image);

    // Sửa dấu toàn bài (bỏ hết dấu khác với bản gốc có dấu).
    harness.state_mut().import.text = "Noi dung nhan dang tu anh mau chup trang sach.".to_owned();
    harness.run();
    harness.get_by_label("Kiểm tra bản nháp").click();
    harness.run();

    assert_eq!(
        harness.state().import.source,
        SourceKind::Image,
        "sửa dấu toàn bài OCR vẫn phải giữ nguồn Image"
    );
    assert!(
        harness
            .state()
            .import
            .warnings
            .contains(&DraftWarning::OcrNeedsCheck),
        "sửa dấu toàn bài OCR vẫn phải giữ lời nhắc OCR"
    );
}

#[test]
fn trimming_more_than_40_percent_of_ocr_text_keeps_source_and_ocr_warning() {
    let backend = Arc::new(TestBackend::default());
    let mut harness = open_import_tab(backend);

    harness.state_mut().import.file_path = "/tmp/anh-dai.png".to_owned();
    harness.run();
    harness.get_by_label("Nhập từ tệp").click();
    harness.run();
    assert_eq!(harness.state().import.source, SourceKind::Image);

    // Cắt bớt hơn 40% (chỉ giữ 4/9 từ = 44% bản gốc).
    harness.state_mut().import.text = "Nội dung nhận dạng".to_owned();
    harness.run();
    harness.get_by_label("Kiểm tra bản nháp").click();
    harness.run();

    assert_eq!(
        harness.state().import.source,
        SourceKind::Image,
        "chỉ cắt bớt đoạn thừa của bài OCR phải giữ nguồn Image"
    );
    assert!(
        harness
            .state()
            .import
            .warnings
            .contains(&DraftWarning::OcrNeedsCheck),
        "chỉ cắt bớt đoạn thừa của bài OCR phải giữ lời nhắc OCR"
    );
}

#[test]
fn import_file_button_with_existing_draft_asks_confirmation_and_cancel_keeps_draft() {
    let backend = Arc::new(TestBackend::default());
    let mut harness = open_import_tab(backend.clone());

    let draft_title = "Bản nháp đang soạn";
    let draft_text = "Nội dung học sinh đang gõ dở cần giữ nguyên.";
    harness.state_mut().import.title = draft_title.to_owned();
    harness.state_mut().import.text = draft_text.to_owned();
    harness.state_mut().import.file_path = "/tmp/tai-lieu-moi.png".to_owned();
    harness.run();

    harness.get_by_label("Nhập từ tệp").click();
    harness.run();

    assert_eq!(
        backend.count_submitted(|c| matches!(c, Command::ImportFile { .. })),
        0,
        "bấm Nhập từ tệp khi đang có bản nháp phải hỏi xác nhận trước khi gửi lệnh"
    );
    assert!(
        harness.query_by_label_contains("Ghi đè bản nháp").is_some(),
        "phải hiện nút xác nhận Ghi đè bản nháp"
    );

    harness.get_by_label("Hủy").click();
    harness.run();

    assert_eq!(
        backend.count_submitted(|c| matches!(c, Command::ImportFile { .. })),
        0
    );
    assert_eq!(harness.state().import.title, draft_title);
    assert_eq!(harness.state().import.text, draft_text);
    assert!(harness.query_by_label_contains("Ghi đè bản nháp").is_none());

    // Bấm lại và xác nhận ghi đè -> gửi đúng lệnh ImportFile.
    harness.get_by_label("Nhập từ tệp").click();
    harness.run();
    harness.get_by_label("Ghi đè bản nháp").click();
    harness.run();

    assert_eq!(
        backend.count_submitted(|c| matches!(c, Command::ImportFile { .. })),
        1,
        "xác nhận ghi đè từ nút Nhập từ tệp phải gửi Command::ImportFile"
    );
    assert_eq!(harness.state().import.title, "tai-lieu-moi");
}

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

// ---------- Vòng 3 (Bảo QA PR #15 @ 682aac5): so khớp giữ thứ tự (LCS) ----------

fn load_real_set_texts() -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/sets");
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("đọc được thư mục content/sets")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("readclue"))
        .collect();
    entries.sort();

    let mut out = Vec::new();
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let raw = std::fs::read_to_string(&path).expect("đọc được tệp .readclue");
        let text_line = raw
            .lines()
            .find(|line| line.trim_start().starts_with("\"text\": \""))
            .expect("tệp .readclue phải có trường text trong document");
        let after_key = text_line.trim_start().strip_prefix("\"text\": \"").unwrap();
        let body = after_key
            .strip_suffix("\",")
            .or_else(|| after_key.strip_suffix('"'))
            .unwrap();
        let text = unescape_json_string(body);
        out.push((name, text));
    }
    assert!(out.len() >= 10, "cần đủ 10 bài mẫu thật trong content/sets");
    out
}

fn unescape_json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn first_paragraphs(text: &str, n: usize) -> String {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .take(n)
        .collect::<Vec<_>>()
        .join("\n")
}

fn strip_accents_for_test(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ'
            | 'ẩ' | 'ẫ' | 'ậ' => 'a',
            'À' | 'Á' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ằ' | 'Ắ' | 'Ẳ' | 'Ẵ' | 'Ặ' | 'Â' | 'Ầ' | 'Ấ'
            | 'Ẩ' | 'Ẫ' | 'Ậ' => 'A',
            'đ' => 'd',
            'Đ' => 'D',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => {
                'e'
            }
            'È' | 'É' | 'Ẻ' | 'Ẽ' | 'Ẹ' | 'Ê' | 'Ề' | 'Ế' | 'Ể' | 'Ễ' | 'Ệ' => {
                'E'
            }
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
            'Ì' | 'Í' | 'Ỉ' | 'Ĩ' | 'Ị' => 'I',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ'
            | 'ở' | 'ỡ' | 'ợ' => 'o',
            'Ò' | 'Ó' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ồ' | 'Ố' | 'Ổ' | 'Ỗ' | 'Ộ' | 'Ơ' | 'Ờ' | 'Ớ'
            | 'Ở' | 'Ỡ' | 'Ợ' => 'O',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => {
                'u'
            }
            'Ù' | 'Ú' | 'Ủ' | 'Ũ' | 'Ụ' | 'Ư' | 'Ừ' | 'Ứ' | 'Ử' | 'Ữ' | 'Ự' => {
                'U'
            }
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
            'Ỳ' | 'Ý' | 'Ỷ' | 'Ỹ' | 'Ỵ' => 'Y',
            other => other,
        })
        .collect()
}

fn check_ocr_then_replace(orig: &str, replacement: &str) -> (SourceKind, bool) {
    let mut state = rc_app::import::ImportState::default();
    state.on_draft_loaded(Draft {
        title: "Bài OCR".to_owned(),
        text: orig.to_owned(),
        words: orig.split_whitespace().count() as u32,
        source: SourceKind::Image,
        warnings: vec![DraftWarning::OcrNeedsCheck],
    });
    state.text = replacement.to_owned();
    state.checking_draft = true;
    state.on_draft_loaded(Draft {
        title: "Bài sau khi sửa".to_owned(),
        text: replacement.to_owned(),
        words: replacement.split_whitespace().count() as u32,
        source: SourceKind::Paste,
        warnings: Vec::new(),
    });
    (
        state.source,
        state.warnings.contains(&DraftWarning::OcrNeedsCheck),
    )
}

#[test]
fn real_passages_ocr_three_paragraphs_replaced_with_one_other_paragraph_is_paste() {
    let sets = load_real_set_texts();
    let mut misclassified = Vec::new();
    for (i, (orig_name, orig_text)) in sets.iter().enumerate() {
        let ocr = first_paragraphs(orig_text, 3);
        for (j, (other_name, other_text)) in sets.iter().enumerate() {
            if i == j {
                continue;
            }
            let pasted = first_paragraphs(other_text, 1);
            let (source, has_ocr) = check_ocr_then_replace(&ocr, &pasted);
            if source != SourceKind::Paste || has_ocr {
                misclassified.push(format!(
                    "{orig_name} -> {other_name} ({source:?}, ocr={has_ocr})"
                ));
            }
        }
    }
    assert!(
        misclassified.is_empty(),
        "OCR 3 đoạn rồi dán 1 đoạn bài khác phải đổi về Paste & bỏ lời nhắc OCR, nhưng sai {}/90 cặp: {:?}",
        misclassified.len(),
        &misclassified[..misclassified.len().min(10)]
    );
}

#[test]
fn real_passages_ocr_two_paragraphs_replaced_with_one_other_paragraph_is_paste() {
    let sets = load_real_set_texts();
    let mut misclassified = Vec::new();
    for (i, (orig_name, orig_text)) in sets.iter().enumerate() {
        let ocr = first_paragraphs(orig_text, 2);
        for (j, (other_name, other_text)) in sets.iter().enumerate() {
            if i == j {
                continue;
            }
            let pasted = first_paragraphs(other_text, 1);
            let (source, has_ocr) = check_ocr_then_replace(&ocr, &pasted);
            if source != SourceKind::Paste || has_ocr {
                misclassified.push(format!(
                    "{orig_name} -> {other_name} ({source:?}, ocr={has_ocr})"
                ));
            }
        }
    }
    assert!(
        misclassified.is_empty(),
        "OCR 2 đoạn rồi dán 1 đoạn bài khác phải đổi về Paste & bỏ lời nhắc OCR, nhưng sai {}/90 cặp: {:?}",
        misclassified.len(),
        &misclassified[..misclassified.len().min(10)]
    );
}

#[test]
fn real_passages_full_or_short_replaced_with_other_passage_is_paste() {
    let sets = load_real_set_texts();
    for (i, (orig_name, orig_text)) in sets.iter().enumerate() {
        let (_, other_text) = &sets[(i + 1) % sets.len()];
        // Dài -> dài khác
        let (source, has_ocr) = check_ocr_then_replace(orig_text, other_text);
        assert_eq!(source, SourceKind::Paste, "dài -> dài khác: {orig_name}");
        assert!(!has_ocr, "dài -> dài khác phải bỏ OCR: {orig_name}");

        // Dài -> 1 đoạn bài khác
        let other_one_para = first_paragraphs(other_text, 1);
        let (source, has_ocr) = check_ocr_then_replace(orig_text, &other_one_para);
        assert_eq!(source, SourceKind::Paste, "dài -> 1 đoạn khác: {orig_name}");
        assert!(!has_ocr, "dài -> 1 đoạn khác phải bỏ OCR: {orig_name}");

        // Ngắn -> dài khác
        let short_ocr = first_paragraphs(orig_text, 1);
        let (source, has_ocr) = check_ocr_then_replace(&short_ocr, other_text);
        assert_eq!(source, SourceKind::Paste, "ngắn -> dài khác: {orig_name}");
        assert!(!has_ocr, "ngắn -> dài khác phải bỏ OCR: {orig_name}");
    }
}

#[test]
fn very_short_passages_handle_same_and_different_text() {
    assert_eq!(
        check_ocr_then_replace("mèo", "mèo"),
        (SourceKind::Image, true)
    );
    assert_eq!(
        check_ocr_then_replace("mèo", "chó"),
        (SourceKind::Paste, false)
    );
    assert_eq!(
        check_ocr_then_replace("bầu trời xanh", "đất nước ta"),
        (SourceKind::Paste, false)
    );
}

#[test]
fn real_passage_diacritics_fixed_or_trimmed_keeps_source_and_ocr_warning() {
    let sets = load_real_set_texts();
    for (name, text) in &sets {
        let unaccented = strip_accents_for_test(text);
        assert_eq!(
            check_ocr_then_replace(&unaccented, text),
            (SourceKind::Image, true),
            "sửa dấu toàn bài phải giữ nguồn Image + OCR: {name}"
        );
        let trimmed = first_paragraphs(text, 1);
        assert_eq!(
            check_ocr_then_replace(text, &trimmed),
            (SourceKind::Image, true),
            "cắt bớt còn 1 đoạn phải giữ nguồn Image + OCR: {name}"
        );
    }
}

#[test]
fn long_1500_word_passages_classify_correctly_and_quickly() {
    let sets = load_real_set_texts();
    let long_a = sets[..5]
        .iter()
        .map(|(_, t)| t.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let long_a = std::iter::repeat_n(long_a.as_str(), 2)
        .collect::<Vec<_>>()
        .join("\n");
    let long_b = sets[5..]
        .iter()
        .map(|(_, t)| t.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let long_b = std::iter::repeat_n(long_b.as_str(), 2)
        .collect::<Vec<_>>()
        .join("\n");

    let start = std::time::Instant::now();
    assert_eq!(
        check_ocr_then_replace(&long_a, &long_b),
        (SourceKind::Paste, false),
        "bài 1500 từ thay bằng bài 1500 từ khác phải về Paste"
    );
    let trimmed = first_paragraphs(&long_a, 3);
    assert_eq!(
        check_ocr_then_replace(&long_a, &trimmed),
        (SourceKind::Image, true),
        "bài 1500 từ chỉ cắt bớt vẫn phải giữ Image + OCR"
    );
    let elapsed = start.elapsed();
    assert!(
        elapsed.as_secs() < 5,
        "so khớp bài dài quá chậm: {elapsed:?}"
    );
}

use std::sync::Arc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_app::app::{ReadClueApp, Tab};
use rc_fake::Fake;

fn open_review_tab(fake: Arc<Fake>) -> Harness<'static, ReadClueApp> {
    let mut app = ReadClueApp::new(fake);
    app.active_tab = Tab::Review;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 1200.0))
        .build_ui_state(|ui, app: &mut ReadClueApp| app.render_ui(ui), app);
    harness.run();
    harness
}

#[test]
fn progress_shows_empty_review_and_not_enough_data_states() {
    let fake = Arc::new(Fake::new());
    let harness = open_review_tab(fake);

    // Chưa trả lời câu nào → cả phần ôn tập lẫn thống kê đều có trạng thái trống / chưa đủ dữ liệu
    assert!(
        harness
            .query_by_label_contains("Chưa có câu sai cần ôn lại")
            .is_some(),
        "phải hiện trạng thái trống khi chưa có câu ôn tập"
    );
    assert!(
        harness
            .query_by_label_contains("Chưa có dữ liệu làm bài")
            .is_some(),
        "phải hiện trạng thái trống khi chưa trả lời câu nào"
    );
    assert!(
        harness
            .query_all_by_label_contains("Chưa đủ dữ liệu")
            .next()
            .is_some(),
        "phải hiện nhãn 'Chưa đủ dữ liệu' cho các mức/dạng còn thiếu"
    );
}

#[test]
fn progress_export_and_confirmed_delete_student_data() {
    let fake = Arc::new(Fake::new());
    let mut harness = open_review_tab(fake);

    // Xuất dữ liệu học sinh
    harness.get_by_label("Xuất dữ liệu").click();
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label_contains("Đã xuất dữ liệu học sinh")
            .is_some(),
        "phải xác nhận đã xuất dữ liệu; export_notice={:?}",
        harness.state().progress.export_notice
    );

    // Xóa dữ liệu học sinh phải qua bước xác nhận
    harness.get_by_label("Xóa dữ liệu học sinh").click();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Bạn chắc chắn muốn xóa")
            .is_some(),
        "phải hỏi xác nhận trước khi xóa dữ liệu"
    );
    harness.get_by_label("Xác nhận xóa").click();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Đã xóa toàn bộ dữ liệu học sinh")
            .is_some(),
        "phải xác nhận đã xóa xong dữ liệu"
    );
}

#[test]
fn progress_shows_due_reviews_after_wrong_answer_and_starts_review() {
    let fake = Arc::new(Fake::new());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1024.0, 720.0))
        .build_ui_state(
            |ui, app: &mut ReadClueApp| app.render_ui(ui),
            ReadClueApp::new(fake),
        );
    harness.run();

    // Trả lời một vài câu để tạo câu sai (một trong 4 lựa chọn A..D chắc chắn sai)
    harness.get_by_label_contains("Bắt đầu làm bài").click();
    harness.run();
    for idx in 1..=5 {
        harness.get_by_label_contains("A. ").click();
        harness.run();
        harness.get_by_label("Trả lời").click();
        harness.run();
        if harness.query_by_label_contains("Chưa đúng").is_some() {
            break;
        }
        if idx < 5 {
            harness.get_by_label("Câu tiếp theo").click();
            harness.run();
        }
    }

    // Chuyển sang tab Ôn tập & Tiến độ
    harness.get_by_label("Ôn tập & Tiến độ").click();
    harness.run();

    assert!(
        harness.query_by_label_contains("Bắt đầu ôn tập").is_some(),
        "có câu sai phải hiện nút Bắt đầu ôn tập"
    );
    assert!(
        harness.query_all_by_label_contains("70%").next().is_some(),
        "phải hiện tỉ lệ phần trăm từ analytics của rc-fake"
    );
    assert!(
        harness
            .query_all_by_label_contains("Chưa đủ dữ liệu")
            .next()
            .is_some(),
        "phải giữ nhãn 'Chưa đủ dữ liệu' cho nhóm chưa đủ câu"
    );

    harness.get_by_label("Bắt đầu ôn tập").click();
    harness.run();
    assert!(
        harness.query_by_label_contains("Câu 1/").is_some(),
        "bấm Bắt đầu ôn tập phải mở phiên ôn tập"
    );
}

#[test]
fn progress_default_export_path_is_absolute_in_user_home() {
    let app = ReadClueApp::new(Arc::new(Fake::new()));
    let path = std::path::Path::new(&app.progress.export_path);
    assert!(
        path.is_absolute(),
        "đường xuất dữ liệu mặc định phải là đường dẫn tuyệt đối, đang là: {}",
        app.progress.export_path
    );
}

use egui::{Event, ImeEvent, Key, Modifiers, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rc_spike_egui::{SpikeApp, SpikeTab, passage};
use std::path::PathBuf;
use std::time::Instant;

fn screenshot_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("screenshots");
    std::fs::create_dir_all(&dir).expect("tạo thư mục screenshots");
    dir
}

fn build_harness(initial_tab: SpikeTab) -> Harness<'static, SpikeApp> {
    let mut app = SpikeApp::default();
    app.tab = initial_tab;
    let h = Harness::builder()
        .with_size(Vec2::new(980.0, 680.0))
        .with_pixels_per_point(1.0)
        .wgpu()
        .build_ui_state(
            |ui, state: &mut SpikeApp| {
                state.render_ui(ui);
            },
            app,
        );
    rc_spike_egui::install_vietnamese_font(&h.ctx);
    h
}

#[test]
fn render_all_three_tabs_and_measure_1500_words() {
    let out = screenshot_dir();

    // Tab 1: Gõ Telex/VNI
    {
        let mut h = build_harness(SpikeTab::ImeTelexVni);
        h.run_steps(2);
        let img = h.render().expect("render tab 1");
        img.save(out.join("tab1-ime.png")).expect("save tab1-ime.png");
    }

    // Tab 2: Văn bản 1.500 từ + tô sáng căn cứ nhiều dòng
    {
        let mut h = build_harness(SpikeTab::MultiLineSelect);
        h.run_steps(2);
        let mut times_ms = Vec::new();
        for _ in 0..10 {
            let t0 = Instant::now();
            h.run_steps(1);
            times_ms.push(t0.elapsed().as_secs_f32() * 1000.0);
        }
        times_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median_ms = times_ms[times_ms.len() / 2];
        let max_ms = *times_ms.last().unwrap();
        eprintln!(
            "B3_MEASURE passage_words={} frames=10 median_ms={median_ms:.2} max_ms={max_ms:.2}",
            h.state().passage_word_count
        );
        assert!(h.state().passage_word_count >= 1500);
        let img = h.render().expect("render tab 2");
        img.save(out.join("tab2-passage-1500.png"))
            .expect("save tab2-passage-1500.png");
    }

    // Tab 3: Câu hỏi đọc hiểu + AccessKit/VoiceOver
    {
        let mut h = build_harness(SpikeTab::QuizAndA11y);
        h.run_steps(2);
        // Chọn đáp án đúng B rồi nộp bài
        let b_label = format!("B. {}", passage::QUESTION_OPTIONS[1]);
        h.get_by_label(&b_label).click();
        h.run_steps(1);
        h.get_by_label("Nộp bài").click();
        h.run_steps(2);

        assert!(h.state().submitted);
        assert_eq!(h.state().selected_option, Some(1));

        // Kiểm tra AccessKit node chứa nhãn câu hỏi và phản hồi
        h.get_by_label(passage::QUESTION_STEM);
        h.get_by_label("Chính xác! Căn cứ trong bài đọc:");
        h.get_by_label(passage::EVIDENCE_QUOTE);

        let img = h.render().expect("render tab 3");
        img.save(out.join("tab3-quiz-voiceover.png"))
            .expect("save tab3-quiz-voiceover.png");
    }
}

#[test]
fn synthetic_ime_preedit_commit_vietnamese() {
    let mut app = SpikeApp::default();
    app.tab = SpikeTab::ImeTelexVni;
    app.ime_text.clear();

    let mut h = Harness::builder()
        .with_size(Vec2::new(980.0, 680.0))
        .build_ui_state(
            |ui, state: &mut SpikeApp| {
                state.render_ui(ui);
            },
            app,
        );
    rc_spike_egui::install_vietnamese_font(&h.ctx);
    h.run_steps(2);

    // Focus vào ô TextEdit
    let editor = h.get_by_role(egui::accesskit::Role::MultilineTextInput);
    editor.click();
    h.run_steps(1);

    // Giả lập chuỗi sự kiện IME như bộ gõ macOS phát ra (không thay thế gõ thật)
    let sequences = [
        (vec!["t", "ti", "tie", "tiê", "tiếng"], "tiếng "),
        (vec!["V", "Vi", "Vie", "Viê", "Việt"], "Việt "),
        (vec!["đ", "đu", "đư", "đươ", "đường"], "đường "),
        (vec!["n", "ng", "ngu", "ngư", "ngươ", "người"], "người"),
    ];

    for (preedits, commit) in sequences {
        for p in preedits {
            h.input_mut().events.push(Event::Ime(ImeEvent::Preedit {
                text: p.to_owned(),
                active_range_chars: None,
            }));
            h.run_steps(1);
        }
        h.input_mut().events.push(Event::Ime(ImeEvent::Commit(commit.to_owned())));
        h.run_steps(1);
    }

    let got = h.state().ime_text.clone();
    eprintln!("B3_MEASURE synthetic_ime_result={got:?}");
    assert_eq!(
        got, "tiếng Việt đường người",
        "Mất hoặc lặp chữ khi xử lý sự kiện IME giả lập"
    );
}

#[test]
fn keyboard_tab_and_submit_quiz() {
    let mut h = Harness::builder()
        .with_size(Vec2::new(980.0, 680.0))
        .build_ui_state(
            |ui, state: &mut SpikeApp| {
                state.render_ui(ui);
            },
            {
                let mut a = SpikeApp::default();
                a.tab = SpikeTab::QuizAndA11y;
                a
            },
        );
    rc_spike_egui::install_vietnamese_font(&h.ctx);
    h.run_steps(2);

    // Focus vào radio A bằng click rồi dùng Tab / Space
    let opt_b = format!("B. {}", passage::QUESTION_OPTIONS[1]);
    h.get_by_label(&opt_b).focus();
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::NONE, Key::Space);
    h.run_steps(1);
    assert_eq!(h.state().selected_option, Some(1), "Space phải chọn được radio đang focus");

    // Nhấn Tab để tới nút Nộp bài và nhấn Enter
    h.key_press_modifiers(Modifiers::NONE, Key::Tab);
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::NONE, Key::Tab);
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::NONE, Key::Tab);
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::NONE, Key::Enter);
    h.run_steps(1);

    eprintln!(
        "B3_MEASURE keyboard_selected={:?} submitted={}",
        h.state().selected_option,
        h.state().submitted
    );
    assert!(h.state().submitted, "Phải nộp bài được bằng bàn phím (Tab + Enter)");
}

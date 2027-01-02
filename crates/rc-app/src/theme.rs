//! Phông chữ tiếng Việt (Be Vietnam Pro, OFL-1.1), bảng màu và nhận diện VietReadClue.

use std::sync::Arc;

use egui::{
    Color32, ColorImage, FontData, FontDefinitions, FontFamily, FontId, Style, TextStyle,
    TextureHandle, TextureOptions, Visuals,
};

const BE_VIETNAM_PRO_REGULAR: &[u8] = include_bytes!("../assets/fonts/BeVietnamPro-Regular.ttf");
const BE_VIETNAM_PRO_BOLD: &[u8] = include_bytes!("../assets/fonts/BeVietnamPro-Bold.ttf");
const LOGO_HORIZONTAL_PNG: &[u8] = include_bytes!("../assets/brand/vietreadclue-ngang.png");
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/brand/vietreadclue-icon-256.png");

/// Tỉ lệ gốc của logo ngang `vietreadclue-ngang.svg` (`347 x 64`).
pub const LOGO_ASPECT_RATIO: f32 = 347.0 / 64.0;
pub const LOGO_HEIGHT_PX: f32 = 28.0;

pub const FONT_FAMILY_BOLD: &str = "be_vietnam_pro_bold";
pub const FONT_FAMILY_REGULAR: &str = "be_vietnam_pro_regular";

/// Cỡ chữ và khoảng cách dòng cho bài đọc (tăng line_height để hộp tô sáng căn cứ không chạm dòng dưới).
pub const PASSAGE_FONT_SIZE: f32 = 16.5;
pub const PASSAGE_LINE_HEIGHT: f32 = 30.0;

// Giữ đúng các mã màu thương hiệu bị khóa bởi `tests/shell.rs` (`thuong-hieu/chot/mau.css`),
// đồng thời làm dịu viền, thanh trên và nền nút phụ sang trung tính để bớt sắc tím/vàng xỉn.
pub const BG_PAGE: Color32 = Color32::from_rgb(0xee, 0xed, 0xf9); // #eeedf9 (pinned by tests/shell.rs)
pub const BG_CARD: Color32 = Color32::from_rgb(0xff, 0xff, 0xff); // #ffffff
pub const BG_PAPER: Color32 = Color32::from_rgb(0xff, 0xfd, 0xf8); // #fffdf8 — trang sách ấm nhẹ
pub const BG_HEADER: Color32 = Color32::from_rgb(0xff, 0xff, 0xff); // #ffffff
pub const BG_RAISED: Color32 = Color32::from_rgb(0xef, 0xef, 0xf2); // #efeff2
pub const BG_RAISED_HOVER: Color32 = Color32::from_rgb(0xe6, 0xe6, 0xeb); // #e6e6eb
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0xd4, 0xd3, 0xe0); // #d4d3e0 — dịu hơn, đỡ đóng khung cứng
pub const RULE_SUBTLE: Color32 = Color32::from_rgb(0xe3, 0xe2, 0xed); // #e3e2ed — đường kẻ mảnh phân tách tiêu đề/nội dung

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0x19, 0x16, 0x40); // #191640 (pinned)
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x43, 0x40, 0x61); // #434061
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x5b, 0x58, 0x75); // #5b5875 (pinned)

pub const ACCENT: Color32 = Color32::from_rgb(0x37, 0x32, 0x7f); // #37327f (pinned)
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0xdc, 0xd9, 0xf4); // #dcd9f4
pub const MINT: Color32 = Color32::from_rgb(0x8f, 0xe3, 0xb0); // #8fe3b0 (pinned)

pub const EVIDENCE_BG: Color32 = MINT;
pub const EVIDENCE_TEXT: Color32 = TEXT_PRIMARY;
pub const EVIDENCE_UNDERLINE: Color32 = ACCENT;

pub const OK_BG: Color32 = Color32::from_rgb(0xe2, 0xf5, 0xea); // #e2f5ea
pub const OK_TEXT: Color32 = Color32::from_rgb(0x1c, 0x6b, 0x45); // #1c6b45 (pinned)

pub const ERR_BG: Color32 = Color32::from_rgb(0xfa, 0xe6, 0xe8); // #fae6e8
pub const ERR_TEXT: Color32 = Color32::from_rgb(0xa3, 0x26, 0x2f); // #a3262f (pinned)

pub const WARN_BG: Color32 = Color32::from_rgb(0xfd, 0xf4, 0xdf); // #fdf4df
pub const WARN_TEXT: Color32 = Color32::from_rgb(0x7e, 0x4e, 0x0c); // #7e4e0c

// Bo góc theo thang lồng nhau: khung thẻ > ô con/nút > nhãn
pub const CARD_RADIUS: u8 = 12;
pub const INNER_RADIUS: u8 = 8;
pub const CONTROL_RADIUS: u8 = 8;
pub const TAG_RADIUS: u8 = 6;

/// Nạp icon cửa sổ VietReadClue từ PNG nhúng sẵn.
pub fn load_app_icon() -> Result<egui::IconData, String> {
    eframe::icon_data::from_png_bytes(APP_ICON_PNG)
        .map_err(|e| format!("không giải mã được icon ứng dụng: {e}"))
}

/// Nạp texture logo ngang VietReadClue (xuất từ SVG gốc, nền trong suốt, độ nét cao).
pub fn load_logo_texture(ctx: &egui::Context) -> Option<TextureHandle> {
    let icon = eframe::icon_data::from_png_bytes(LOGO_HORIZONTAL_PNG).ok()?;
    let image =
        ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
    Some(ctx.load_texture("vrc_logo_horizontal", image, TextureOptions::LINEAR))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        FONT_FAMILY_REGULAR.to_owned(),
        Arc::new(FontData::from_static(BE_VIETNAM_PRO_REGULAR)),
    );
    fonts.font_data.insert(
        FONT_FAMILY_BOLD.to_owned(),
        Arc::new(FontData::from_static(BE_VIETNAM_PRO_BOLD)),
    );

    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        list.insert(0, FONT_FAMILY_REGULAR.to_owned());
    }
    fonts.families.insert(
        FontFamily::Name(FONT_FAMILY_BOLD.into()),
        vec![FONT_FAMILY_BOLD.to_owned(), FONT_FAMILY_REGULAR.to_owned()],
    );
    if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
        list.push(FONT_FAMILY_REGULAR.to_owned());
    }

    ctx.set_fonts(fonts);
}

pub fn apply_theme(ctx: &egui::Context) {
    install_fonts(ctx);

    let mut visuals = Visuals::light();
    visuals.panel_fill = BG_PAGE;
    visuals.window_fill = BG_CARD;
    visuals.extreme_bg_color = BG_CARD;
    visuals.faint_bg_color = BG_RAISED;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.selection.bg_fill = ACCENT_SOFT;
    visuals.selection.stroke = egui::Stroke::new(1.5, ACCENT);
    visuals.hyperlink_color = ACCENT;

    visuals.widgets.noninteractive.bg_fill = BG_PAGE;
    visuals.widgets.noninteractive.weak_bg_fill = BG_PAGE;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(CONTROL_RADIUS);

    visuals.widgets.inactive.bg_fill = BG_RAISED;
    visuals.widgets.inactive.weak_bg_fill = BG_RAISED;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(CONTROL_RADIUS);

    visuals.widgets.hovered.bg_fill = BG_RAISED_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_RAISED_HOVER;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, ACCENT);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(CONTROL_RADIUS);

    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.weak_bg_fill = ACCENT;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, ACCENT);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(CONTROL_RADIUS);

    visuals.widgets.open.bg_fill = BG_RAISED_HOVER;
    visuals.widgets.open.weak_bg_fill = BG_RAISED_HOVER;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.open.corner_radius = egui::CornerRadius::same(CONTROL_RADIUS);

    let mut style = Style {
        visuals,
        ..Default::default()
    };
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 8.0);
    style.spacing.window_margin = egui::Margin::same(16);

    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(24.0, FontFamily::Name(FONT_FAMILY_BOLD.into())),
    );
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.0));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(12.0));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(13.0));

    ctx.set_theme(egui::Theme::Light);
    ctx.set_style_of(egui::Theme::Light, style);
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_FAMILY_BOLD.into()))
}

/// Khung thẻ "trang sách" dùng chung cho các màn (nền giấy ấm, đổ bóng nhẹ, chừa lề trái cho gáy chàm).
pub fn paper_card(vertical_pad: i8) -> egui::Frame {
    egui::Frame::NONE
        .fill(BG_PAPER)
        .stroke(egui::Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CARD_RADIUS)
        .shadow(egui::Shadow {
            offset: [0, 2],
            blur: 8,
            spread: 0,
            color: Color32::from_black_alpha(10),
        })
        .inner_margin(egui::Margin {
            left: 20,
            right: 16,
            top: vertical_pad,
            bottom: vertical_pad,
        })
}

/// Vẽ gáy sách dọc mảnh bên trái thẻ.
pub fn paint_left_spine(ui: &egui::Ui, rect: egui::Rect, color: Color32) {
    let spine = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rect.top() + 8.0),
        egui::pos2(rect.left() + 4.0, rect.bottom() - 8.0),
    );
    ui.painter().rect_filled(spine, 2.0, color);
}

/// Đường kẻ mảnh phân tách tiêu đề và nội dung trong thẻ trang sách.
pub fn section_rule(ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, RULE_SUBTLE);
}

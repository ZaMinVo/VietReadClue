//! Phông chữ tiếng Việt (Be Vietnam Pro, OFL-1.1) và bảng màu đọc hiểu.

use std::sync::Arc;

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Style, TextStyle, Visuals};

const BE_VIETNAM_PRO_REGULAR: &[u8] = include_bytes!("../assets/fonts/BeVietnamPro-Regular.ttf");
const BE_VIETNAM_PRO_BOLD: &[u8] = include_bytes!("../assets/fonts/BeVietnamPro-Bold.ttf");

pub const FONT_FAMILY_BOLD: &str = "be_vietnam_pro_bold";
pub const FONT_FAMILY_REGULAR: &str = "be_vietnam_pro_regular";

/// Cỡ chữ và khoảng cách dòng cho bài đọc (tăng line_height để hộp tô sáng căn cứ không chạm dòng dưới).
pub const PASSAGE_FONT_SIZE: f32 = 16.0;
pub const PASSAGE_LINE_HEIGHT: f32 = 28.0;

pub const BG_PAGE: Color32 = Color32::from_rgb(248, 249, 246);
pub const BG_CARD: Color32 = Color32::from_rgb(255, 255, 255);
pub const BG_HEADER: Color32 = Color32::from_rgb(240, 244, 239);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(212, 220, 210);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(28, 34, 30);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(92, 102, 95);

pub const ACCENT: Color32 = Color32::from_rgb(28, 107, 74);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(225, 242, 234);

pub const EVIDENCE_BG: Color32 = Color32::from_rgb(255, 236, 153);
pub const EVIDENCE_TEXT: Color32 = Color32::from_rgb(28, 28, 20);

pub const OK_BG: Color32 = Color32::from_rgb(226, 246, 232);
pub const OK_TEXT: Color32 = Color32::from_rgb(20, 104, 48);

pub const ERR_BG: Color32 = Color32::from_rgb(253, 232, 230);
pub const ERR_TEXT: Color32 = Color32::from_rgb(160, 36, 30);

pub const WARN_BG: Color32 = Color32::from_rgb(254, 244, 218);
pub const WARN_TEXT: Color32 = Color32::from_rgb(132, 82, 12);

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
    visuals.faint_bg_color = Color32::from_rgb(241, 244, 240);
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.selection.bg_fill = ACCENT_SOFT;
    visuals.selection.stroke.color = ACCENT;
    visuals.widgets.noninteractive.bg_stroke.color = BORDER_SUBTLE;
    visuals.widgets.inactive.bg_stroke.color = BORDER_SUBTLE;
    visuals.widgets.hovered.bg_stroke.color = ACCENT;
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.fg_stroke.color = Color32::WHITE;
    visuals.hyperlink_color = ACCENT;

    let mut style = Style {
        visuals,
        ..Default::default()
    };
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.window_margin = egui::Margin::same(16);

    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(22.0, FontFamily::Name(FONT_FAMILY_BOLD.into())),
    );
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(15.0));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(13.0));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(13.5));

    ctx.set_theme(egui::Theme::Light);
    ctx.set_style_of(egui::Theme::Light, style);
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_FAMILY_BOLD.into()))
}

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
pub const PASSAGE_FONT_SIZE: f32 = 16.0;
pub const PASSAGE_LINE_HEIGHT: f32 = 28.0;

// Bảng màu Chàm bạc hà theo `thuong-hieu/chot/mau.css`
pub const BG_PAGE: Color32 = Color32::from_rgb(0xee, 0xed, 0xf9); // #eeedf9
pub const BG_CARD: Color32 = Color32::from_rgb(0xff, 0xff, 0xff); // #ffffff
pub const BG_HEADER: Color32 = Color32::from_rgb(0xe5, 0xe3, 0xf4); // #e5e3f4
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0xcb, 0xc8, 0xe0); // #cbc8e0

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0x19, 0x16, 0x40); // #191640
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x5b, 0x58, 0x75); // #5b5875

pub const ACCENT: Color32 = Color32::from_rgb(0x37, 0x32, 0x7f); // #37327f
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0xe0, 0xde, 0xf5); // #e0def5
pub const MINT: Color32 = Color32::from_rgb(0x8f, 0xe3, 0xb0); // #8fe3b0

pub const EVIDENCE_BG: Color32 = MINT;
pub const EVIDENCE_TEXT: Color32 = TEXT_PRIMARY;
pub const EVIDENCE_UNDERLINE: Color32 = ACCENT;

pub const OK_BG: Color32 = Color32::from_rgb(0xe2, 0xf5, 0xea); // #e2f5ea
pub const OK_TEXT: Color32 = Color32::from_rgb(0x1c, 0x6b, 0x45); // #1c6b45

pub const ERR_BG: Color32 = Color32::from_rgb(0xfa, 0xe6, 0xe8); // #fae6e8
pub const ERR_TEXT: Color32 = Color32::from_rgb(0xa3, 0x26, 0x2f); // #a3262f

// Màu cảnh báo giữ nguyên.
pub const WARN_BG: Color32 = Color32::from_rgb(254, 244, 218);
pub const WARN_TEXT: Color32 = Color32::from_rgb(132, 82, 12);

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
    visuals.faint_bg_color = BG_HEADER;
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

//! Oxide visual theme system and responsive sizing engine.
//! Supports Light, Dark, Pitch Black (AMOLED #000000), and optional Android 12+ Dynamic Accent.
//! Uses crisp system fonts (Roboto Regular/Medium on Android, Segoe UI/egui default on desktop)
//! with egui's built-in fonts as fallback so glyphs never glitch or show missing boxes.

use egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, RichText,
    Stroke, TextStyle,
};
use std::sync::Arc;

use crate::models::SafeInsets;

// Semantic status accents (constant across themes)
pub const OPTIMAL_GREEN: Color32 = Color32::from_rgb(0x10, 0xB9, 0x81);
pub const ADVISORY_AMBER: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
pub const CRITICAL_RED: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);
pub const INFO_CYAN: Color32 = Color32::from_rgb(0x38, 0xBD, 0xF8);

pub const MEDIUM_FONT_FAMILY: &str = "OxideMedium";
pub const SEMIBOLD_FONT_FAMILY: &str = "OxideSemiBold";
pub const BOLD_FONT_FAMILY: &str = "OxideBold";

// Official full static Vercel Geist font files (downloaded fresh)
const GEIST_REGULAR_BYTES: &[u8] = include_bytes!("../assets/fonts/Geist-Regular.ttf");
const GEIST_MEDIUM_BYTES: &[u8] = include_bytes!("../assets/fonts/Geist-Medium.ttf");
const GEIST_SEMIBOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/Geist-SemiBold.ttf");
const GEIST_BOLD_BYTES: &[u8] = include_bytes!("../assets/fonts/Geist-Bold.ttf");
const GEIST_MONO_BYTES: &[u8] = include_bytes!("../assets/fonts/GeistMono-Regular.ttf");

pub fn medium_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MEDIUM_FONT_FAMILY.into()))
}

pub fn medium_text(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(medium_font(size))
        .color(color)
}

pub fn semibold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD_FONT_FAMILY.into()))
}

pub fn semibold_text(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(semibold_font(size))
        .color(color)
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD_FONT_FAMILY.into()))
}

pub fn bold_text(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(bold_font(size))
        .color(color)
}

/// Responsive layout metrics computed dynamically from the device's viewport and safe insets.
/// Adapts smoothly across narrow phones (320dp), standard phones (360-412dp), tall/wide phones (440dp+),
/// foldables, and tablets.
#[derive(Debug, Clone, Copy)]
pub struct ResponsiveLayout {
    pub screen_width: f32,
    pub safe_top: f32,
    pub safe_bottom: f32,
    pub safe_left: f32,
    pub safe_right: f32,
    pub content_width: f32,
    pub outer_pad: f32,
    pub card_pad: f32,
    pub card_gap: f32,
    pub card_radius: u8,
    pub inner_radius: u8,
    pub sub_gap: f32,
    pub gauge_size: f32,
    pub gauge_radius: f32,
    pub gauge_stroke: f32,
    pub gauge_pct_size: f32,
    pub health_sub_height: f32,
    pub uad_metric_height: f32,
    pub header_title_size: f32,
    pub badge_text_size: f32,
    pub option_text_size: f32,
    pub body_size: f32,
    pub small_size: f32,
    pub bottom_bar_width: f32,
    pub bottom_bar_height: f32,
    pub bottom_bar_margin: f32,
    pub scroll_top_pad: f32,
    pub scroll_bottom_pad: f32,
    pub dialog_width: f32,
    pub is_compact: bool,
}

impl ResponsiveLayout {
    pub fn from_screen(screen_width: f32, insets: SafeInsets) -> Self {
        let safe_left = insets.left.max(0.0);
        let safe_right = insets.right.max(0.0);
        let safe_top = insets.top.max(0.0);
        let safe_bottom = insets.bottom.max(0.0);
        let usable_width = (screen_width - safe_left - safe_right).max(280.0);
        let is_compact = usable_width < 370.0;

        let outer_pad = if usable_width < 350.0 {
            10.0
        } else if usable_width < 395.0 {
            13.0
        } else if usable_width < 520.0 {
            16.0
        } else {
            24.0
        };

        let content_width = (usable_width - outer_pad * 2.0).min(520.0);
        let card_pad = if is_compact { 14.0 } else { 18.0 };
        let card_gap = if is_compact { 12.0 } else { 14.0 };
        let sub_gap = if is_compact { 6.0 } else { 8.0 };
        let card_radius = if is_compact { 22 } else { 26 };
        let inner_radius = if is_compact { 14 } else { 16 };

        let gauge_size = (content_width * 0.56).clamp(164.0, 224.0);
        let gauge_stroke = (gauge_size * 0.068).clamp(10.0, 15.0);
        let gauge_radius = (gauge_size - gauge_stroke) * 0.44;
        let gauge_pct_size = (gauge_size * 0.21).clamp(32.0, 44.0);

        let health_sub_height = if is_compact { 108.0 } else { 102.0 };
        let uad_metric_height = if is_compact { 86.0 } else { 82.0 };

        let header_title_size = if is_compact { 11.8 } else { 12.8 };
        let badge_text_size = if is_compact { 10.6 } else { 11.4 };
        let option_text_size = if is_compact { 11.0 } else { 12.2 };
        let body_size = if is_compact { 12.2 } else { 13.0 };
        let small_size = if is_compact { 10.6 } else { 11.4 };

        let bottom_bar_height = (content_width * 0.148).clamp(52.0, 68.0);
        let bottom_bar_margin = safe_bottom + (content_width * 0.030).clamp(10.0, 16.0);
        let bottom_bar_width = content_width.clamp(260.0, 500.0);
        let scroll_top_pad = safe_top + 12.0;
        let scroll_bottom_pad = bottom_bar_margin + bottom_bar_height + 24.0;
        let dialog_width = (usable_width - 28.0).clamp(260.0, 380.0);

        Self {
            screen_width,
            safe_top,
            safe_bottom,
            safe_left,
            safe_right,
            content_width,
            outer_pad,
            card_pad,
            card_gap,
            card_radius,
            inner_radius,
            sub_gap,
            gauge_size,
            gauge_radius,
            gauge_stroke,
            gauge_pct_size,
            health_sub_height,
            uad_metric_height,
            header_title_size,
            badge_text_size,
            option_text_size,
            body_size,
            small_size,
            bottom_bar_width,
            bottom_bar_height,
            bottom_bar_margin,
            scroll_top_pad,
            scroll_bottom_pad,
            dialog_width,
            is_compact,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OxidePalette {
    pub is_dark: bool,
    pub background: Color32,
    pub card_surface: Color32,
    pub inner_card_surface: Color32,
    pub pill_surface: Color32,
    pub on_surface: Color32,
    pub on_surface_variant: Color32,
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub gauge_track: Color32,
    pub gauge_arc: Color32,
    pub primary: Color32,
    pub active_pill_bg: Color32,
    pub active_pill_fg: Color32,
    pub glass_bar_bg: Color32,
    pub glass_bar_border: Color32,
}

/// Returns crisp black or white foreground text color for any accent pill background.
pub fn readable_on_color(bg: Color32) -> Color32 {
    let lum = (0.299 * bg.r() as f32 + 0.587 * bg.g() as f32 + 0.114 * bg.b() as f32) / 255.0;
    if lum > 0.58 {
        Color32::from_rgb(0x0B, 0x0E, 0x14)
    } else {
        Color32::WHITE
    }
}

impl OxidePalette {
    pub fn light(dynamic_accent: Option<Color32>) -> Self {
        let has_monet = dynamic_accent.is_some();
        let primary = dynamic_accent.unwrap_or(Color32::from_rgb(0x0B, 0x0D, 0x0F));
        let bg = if has_monet {
            lerp_color(Color32::from_rgb(0xF8, 0xF9, 0xFA), primary, 0.045)
        } else {
            Color32::from_rgb(0xF8, 0xF9, 0xFA)
        };
        let card = if has_monet {
            lerp_color(Color32::from_rgb(0xFF, 0xFF, 0xFF), primary, 0.035)
        } else {
            Color32::from_rgb(0xFF, 0xFF, 0xFF)
        };
        let inner = if has_monet {
            lerp_color(Color32::from_rgb(0xF1, 0xF3, 0xF5), primary, 0.085)
        } else {
            Color32::from_rgb(0xF1, 0xF3, 0xF5)
        };
        let pill = if has_monet {
            lerp_color(Color32::from_rgb(0xEA, 0xEC, 0xEF), primary, 0.14)
        } else {
            Color32::from_rgb(0xEA, 0xEC, 0xEF)
        };
        let border_subtle = if has_monet {
            lerp_color(Color32::from_rgb(0xDC, 0xE1, 0xE7), primary, 0.18)
        } else {
            Color32::from_rgb(0xDC, 0xE1, 0xE7)
        };
        let border_strong = if has_monet {
            lerp_color(Color32::from_rgb(0xD0, 0xD5, 0xDD), primary, 0.28)
        } else {
            Color32::from_rgb(0xD0, 0xD5, 0xDD)
        };
        let gauge_track = if has_monet {
            lerp_color(Color32::from_rgb(0xE2, 0xE8, 0xF0), primary, 0.20)
        } else {
            Color32::from_rgb(0xD2, 0xE5, 0xF3)
        };
        let active_pill_bg = if has_monet {
            primary
        } else {
            Color32::from_rgb(0x0B, 0x0D, 0x0F)
        };
        let active_pill_fg = if has_monet {
            readable_on_color(active_pill_bg)
        } else {
            Color32::from_rgb(0xFF, 0xFF, 0xFF)
        };
        let glass_bar_bg = with_alpha(
            if has_monet {
                lerp_color(Color32::from_rgb(0xFF, 0xFF, 0xFF), primary, 0.08)
            } else {
                Color32::from_rgb(0xFF, 0xFF, 0xFF)
            },
            0.96,
        );
        let glass_bar_border = if has_monet {
            with_alpha(primary, 0.30)
        } else {
            Color32::from_rgba_unmultiplied(0x0B, 0x0D, 0x0F, 0x26)
        };
        Self {
            is_dark: false,
            background: bg,
            card_surface: card,
            inner_card_surface: inner,
            pill_surface: pill,
            on_surface: Color32::from_rgb(0x11, 0x13, 0x15),
            on_surface_variant: if has_monet {
                lerp_color(Color32::from_rgb(0x52, 0x5A, 0x62), primary, 0.14)
            } else {
                Color32::from_rgb(0x5A, 0x62, 0x6A)
            },
            border_subtle,
            border_strong,
            gauge_track,
            gauge_arc: primary,
            primary,
            active_pill_bg,
            active_pill_fg,
            glass_bar_bg,
            glass_bar_border,
        }
    }

    pub fn dark(dynamic_accent: Option<Color32>) -> Self {
        let has_monet = dynamic_accent.is_some();
        let primary = dynamic_accent.unwrap_or(Color32::from_rgb(0xE2, 0xF1, 0xFF));
        let bg = if has_monet {
            lerp_color(Color32::from_rgb(0x0E, 0x11, 0x16), primary, 0.05)
        } else {
            Color32::from_rgb(0x0E, 0x11, 0x16)
        };
        let card = if has_monet {
            lerp_color(Color32::from_rgb(0x15, 0x19, 0x21), primary, 0.075)
        } else {
            Color32::from_rgb(0x15, 0x19, 0x21)
        };
        let inner = if has_monet {
            lerp_color(Color32::from_rgb(0x1C, 0x22, 0x2B), primary, 0.11)
        } else {
            Color32::from_rgb(0x1C, 0x22, 0x2B)
        };
        let pill = if has_monet {
            lerp_color(Color32::from_rgb(0x25, 0x2C, 0x37), primary, 0.16)
        } else {
            Color32::from_rgb(0x25, 0x2C, 0x37)
        };
        let border_subtle = if has_monet {
            lerp_color(Color32::from_rgb(0x26, 0x30, 0x40), primary, 0.22)
        } else {
            Color32::from_rgb(0x26, 0x30, 0x40)
        };
        let border_strong = if has_monet {
            lerp_color(Color32::from_rgb(0x33, 0x41, 0x55), primary, 0.30)
        } else {
            Color32::from_rgb(0x33, 0x41, 0x55)
        };
        let gauge_track = if has_monet {
            lerp_color(Color32::from_rgb(0x1E, 0x24, 0x2E), primary, 0.22)
        } else {
            Color32::from_rgb(0x1E, 0x2D, 0x3D)
        };
        let active_pill_bg = if has_monet {
            primary
        } else {
            Color32::from_rgb(0xF1, 0xF5, 0xF9)
        };
        let active_pill_fg = if has_monet {
            readable_on_color(active_pill_bg)
        } else {
            Color32::from_rgb(0x0B, 0x0E, 0x14)
        };
        let glass_bar_bg = with_alpha(
            if has_monet {
                lerp_color(Color32::from_rgb(0x13, 0x19, 0x22), primary, 0.10)
            } else {
                Color32::from_rgb(0x13, 0x19, 0x22)
            },
            0.95,
        );
        let glass_bar_border = if has_monet {
            with_alpha(primary, 0.35)
        } else {
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x30)
        };
        Self {
            is_dark: true,
            background: bg,
            card_surface: card,
            inner_card_surface: inner,
            pill_surface: pill,
            on_surface: Color32::from_rgb(0xF1, 0xF5, 0xF9),
            on_surface_variant: if has_monet {
                lerp_color(Color32::from_rgb(0x94, 0xA3, 0xB8), primary, 0.20)
            } else {
                Color32::from_rgb(0x94, 0xA3, 0xB8)
            },
            border_subtle,
            border_strong,
            gauge_track,
            gauge_arc: primary,
            primary,
            active_pill_bg,
            active_pill_fg,
            glass_bar_bg,
            glass_bar_border,
        }
    }

    pub fn pitch_black(dynamic_accent: Option<Color32>) -> Self {
        let has_monet = dynamic_accent.is_some();
        let primary = dynamic_accent.unwrap_or(Color32::from_rgb(0xFF, 0xFF, 0xFF));
        // Keep OLED canvas pure #000000; tint elevated surfaces, pills, borders, and controls subtly with Monet
        let card = if has_monet {
            lerp_color(Color32::from_rgb(0x07, 0x09, 0x0D), primary, 0.055)
        } else {
            Color32::from_rgb(0x07, 0x09, 0x0D)
        };
        let inner = if has_monet {
            lerp_color(Color32::from_rgb(0x14, 0x18, 0x20), primary, 0.095)
        } else {
            Color32::from_rgb(0x14, 0x18, 0x20)
        };
        let pill = if has_monet {
            lerp_color(Color32::from_rgb(0x21, 0x28, 0x34), primary, 0.145)
        } else {
            Color32::from_rgb(0x21, 0x28, 0x34)
        };
        let border_subtle = if has_monet {
            lerp_color(Color32::from_rgb(0x2A, 0x32, 0x40), primary, 0.22)
        } else {
            Color32::from_rgb(0x2A, 0x32, 0x40)
        };
        let border_strong = if has_monet {
            lerp_color(Color32::from_rgb(0x3A, 0x44, 0x56), primary, 0.30)
        } else {
            Color32::from_rgb(0x3A, 0x44, 0x56)
        };
        let gauge_track = if has_monet {
            lerp_color(Color32::from_rgb(0x14, 0x18, 0x20), primary, 0.20)
        } else {
            Color32::from_rgb(0x12, 0x1C, 0x26)
        };
        let active_pill_bg = if has_monet {
            primary
        } else {
            Color32::from_rgb(0xFF, 0xFF, 0xFF)
        };
        let active_pill_fg = if has_monet {
            readable_on_color(active_pill_bg)
        } else {
            Color32::from_rgb(0x00, 0x00, 0x00)
        };
        let glass_bar_bg = with_alpha(
            if has_monet {
                lerp_color(Color32::from_rgb(0x0A, 0x0C, 0x10), primary, 0.085)
            } else {
                Color32::from_rgb(0x0A, 0x0C, 0x10)
            },
            0.96,
        );
        let glass_bar_border = if has_monet {
            with_alpha(primary, 0.35)
        } else {
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0x30)
        };
        Self {
            is_dark: true,
            background: Color32::from_rgb(0x00, 0x00, 0x00),
            card_surface: card,
            inner_card_surface: inner,
            pill_surface: pill,
            on_surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            on_surface_variant: if has_monet {
                lerp_color(Color32::from_rgb(0xAA, 0xB2, 0xBF), primary, 0.18)
            } else {
                Color32::from_rgb(0xAA, 0xB2, 0xBF)
            },
            border_subtle,
            border_strong,
            gauge_track,
            gauge_arc: primary,
            primary,
            active_pill_bg,
            active_pill_fg,
            glass_bar_bg,
            glass_bar_border,
        }
    }

    pub fn resolve(dark_mode: bool, dynamic_palette_rgb: Option<(u32, u32)>) -> Self {
        let to_c = |rgb: u32| {
            Color32::from_rgb(
                ((rgb >> 16) & 0xFF) as u8,
                ((rgb >> 8) & 0xFF) as u8,
                (rgb & 0xFF) as u8,
            )
        };
        if dark_mode {
            // Pitch-black OLED canvas with permanent Material You tonal surfaces is the default Dark Mode
            Self::pitch_black(dynamic_palette_rgb.map(|(d, _)| to_c(d)))
        } else {
            Self::light(dynamic_palette_rgb.map(|(_, l)| to_c(l)))
        }
    }

    pub fn lerp(self, target: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            is_dark: if t > 0.5 { target.is_dark } else { self.is_dark },
            background: lerp_color(self.background, target.background, t),
            card_surface: lerp_color(self.card_surface, target.card_surface, t),
            inner_card_surface: lerp_color(self.inner_card_surface, target.inner_card_surface, t),
            pill_surface: lerp_color(self.pill_surface, target.pill_surface, t),
            on_surface: lerp_color(self.on_surface, target.on_surface, t),
            on_surface_variant: lerp_color(self.on_surface_variant, target.on_surface_variant, t),
            border_subtle: lerp_color(self.border_subtle, target.border_subtle, t),
            border_strong: lerp_color(self.border_strong, target.border_strong, t),
            gauge_track: lerp_color(self.gauge_track, target.gauge_track, t),
            gauge_arc: lerp_color(self.gauge_arc, target.gauge_arc, t),
            primary: lerp_color(self.primary, target.primary, t),
            active_pill_bg: lerp_color(self.active_pill_bg, target.active_pill_bg, t),
            active_pill_fg: lerp_color(self.active_pill_fg, target.active_pill_fg, t),
            glass_bar_bg: lerp_color(self.glass_bar_bg, target.glass_bar_bg, t),
            glass_bar_border: lerp_color(self.glass_bar_border, target.glass_bar_border, t),
        }
    }
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let ch = |x: u8, y: u8| -> u8 {
        ((x as f32) + ((y as f32) - (x as f32)) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_unmultiplied(
        ch(a.r(), b.r()),
        ch(a.g(), b.g()),
        ch(a.b(), b.b()),
        ch(a.a(), b.a()),
    )
}

pub fn with_alpha(c: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        c.r(),
        c.g(),
        c.b(),
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

pub fn install_fonts_and_style(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    // Register full static Vercel Geist TTFs (now rendered cleanly on mobile GLES
    // thanks to the highp shader precision patch in vendor/egui_glow).
    // egui's built-in fonts stay at the tail of each family as Unicode fallback.
    fonts.font_data.insert(
        "GeistRegular".to_owned(),
        Arc::new(FontData::from_static(GEIST_REGULAR_BYTES)),
    );
    fonts.font_data.insert(
        "GeistMedium".to_owned(),
        Arc::new(FontData::from_static(GEIST_MEDIUM_BYTES)),
    );
    fonts.font_data.insert(
        "GeistSemiBold".to_owned(),
        Arc::new(FontData::from_static(GEIST_SEMIBOLD_BYTES)),
    );
    fonts.font_data.insert(
        "GeistBold".to_owned(),
        Arc::new(FontData::from_static(GEIST_BOLD_BYTES)),
    );
    fonts.font_data.insert(
        "GeistMono".to_owned(),
        Arc::new(FontData::from_static(GEIST_MONO_BYTES)),
    );

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "GeistRegular".to_owned());

    let mut medium_list = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    medium_list.insert(0, "GeistMedium".to_owned());
    fonts
        .families
        .insert(FontFamily::Name(MEDIUM_FONT_FAMILY.into()), medium_list);

    let mut semibold_list = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    semibold_list.insert(0, "GeistSemiBold".to_owned());
    fonts
        .families
        .insert(FontFamily::Name(SEMIBOLD_FONT_FAMILY.into()), semibold_list);

    let mut bold_list = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    bold_list.insert(0, "GeistBold".to_owned());
    fonts
        .families
        .insert(FontFamily::Name(BOLD_FONT_FAMILY.into()), bold_list);

    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "GeistMono".to_owned());

    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style
        .text_styles
        .insert(TextStyle::Heading, medium_font(20.0));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(13.5, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Button, medium_font(13.0));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::new(11.5, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::new(11.5, FontFamily::Monospace));
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.scroll.bar_width = 3.0;
    ctx.set_style(style);
}

pub fn apply_palette_to_egui(ctx: &Context, p: &OxidePalette) {
    let mut visuals = if p.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = p.background;
    visuals.window_fill = p.card_surface;
    visuals.window_corner_radius = CornerRadius::same(26);
    visuals.window_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.override_text_color = Some(p.on_surface);
    visuals.selection.bg_fill = with_alpha(p.primary, 0.28);
    visuals.selection.stroke = Stroke::new(1.0_f32, p.primary);

    visuals.widgets.noninteractive.bg_fill = p.card_surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.on_surface);

    visuals.widgets.inactive.bg_fill = p.inner_card_surface;
    visuals.widgets.inactive.weak_bg_fill = p.inner_card_surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.on_surface);

    visuals.widgets.hovered.bg_fill = p.pill_surface;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.primary);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.on_surface);

    visuals.widgets.active.bg_fill = p.active_pill_bg;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.primary);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.active_pill_fg);

    ctx.set_visuals(visuals);
}

//! Reusable responsive Oxide UI components with crisp vector icons and smooth transitions.

use egui::{
    vec2, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, Pos2, Rect, Response,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};

use crate::models::OxideTab;
use crate::theme::{
    bold_font, lerp_color, medium_font, with_alpha, OxidePalette, ResponsiveLayout,
};

#[derive(Debug, Clone, Copy)]
pub enum VectorIcon {
    Heart,
    Shield,
    Palette,
    Bolt,
    Battery,
    Terminal,
}

/// Draws a rounded Android app icon texture, or a themed initial tile fallback when unavailable.
pub fn app_icon_tile(
    ui: &mut Ui,
    palette: &OxidePalette,
    size: f32,
    radius: u8,
    app_name: &str,
    texture: Option<&egui::TextureHandle>,
) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    if let Some(tex) = texture {
        let img = egui::Image::from_texture(tex)
            .fit_to_exact_size(vec2(size, size))
            .corner_radius(CornerRadius::same(radius));
        img.paint_at(ui, rect);
    } else {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(radius),
            with_alpha(palette.primary, 0.16),
        );
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(radius),
            Stroke::new(1.0_f32, with_alpha(palette.primary, 0.35)),
            StrokeKind::Inside,
        );
        let initial = app_name
            .chars()
            .next()
            .map(|c| c.to_ascii_uppercase().to_string())
            .unwrap_or_else(|| "?".to_string());
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            initial,
            medium_font((size * 0.42).clamp(12.0, 18.0)),
            palette.primary,
        );
    }
    rect
}

/// Draws a sharp, resolution-independent vector icon inside a rounded circular chip.
pub fn icon_chip(ui: &mut Ui, palette: &OxidePalette, icon: VectorIcon) {
    let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    p.circle_filled(c, 17.0, with_alpha(palette.primary, 0.14));
    let fg = palette.primary;
    let stroke = Stroke::new(1.5_f32, fg);

    match icon {
        VectorIcon::Heart => {
            p.circle_filled(c + vec2(-3.2, -1.8), 3.6, fg);
            p.circle_filled(c + vec2(3.2, -1.8), 3.6, fg);
            p.add(Shape::convex_polygon(
                vec![c + vec2(-6.5, -0.5), c + vec2(6.5, -0.5), c + vec2(0.0, 6.8)],
                fg,
                Stroke::NONE,
            ));
        }
        VectorIcon::Shield => {
            p.add(Shape::line(
                vec![
                    c + vec2(0.0, -7.2),
                    c + vec2(6.0, -4.5),
                    c + vec2(5.2, 2.0),
                    c + vec2(0.0, 7.2),
                    c + vec2(-5.2, 2.0),
                    c + vec2(-6.0, -4.5),
                    c + vec2(0.0, -7.2),
                ],
                stroke,
            ));
        }
        VectorIcon::Palette => {
            p.circle_stroke(c, 6.8, stroke);
            p.circle_filled(c + vec2(-2.2, -2.0), 1.4, fg);
            p.circle_filled(c + vec2(2.4, -1.5), 1.4, fg);
            p.circle_filled(c + vec2(-1.5, 2.4), 1.4, fg);
        }
        VectorIcon::Bolt => {
            p.add(Shape::convex_polygon(
                vec![
                    c + vec2(1.4, -7.5),
                    c + vec2(-4.8, 1.0),
                    c + vec2(0.2, 1.0),
                    c + vec2(-1.4, 7.5),
                    c + vec2(4.8, -1.0),
                    c + vec2(-0.2, -1.0),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        VectorIcon::Battery => {
            let body = Rect::from_center_size(c + vec2(0.0, 0.8), vec2(9.6, 13.0));
            p.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Inside);
            p.rect_filled(
                Rect::from_center_size(c + vec2(0.0, -6.5), vec2(4.8, 2.2)),
                CornerRadius::same(1),
                fg,
            );
            p.rect_filled(body.shrink2(vec2(2.4, 3.0)), CornerRadius::same(1), fg);
        }
        VectorIcon::Terminal => {
            p.add(Shape::line(
                vec![c + vec2(-5.8, -3.5), c + vec2(-1.5, 0.0), c + vec2(-5.8, 3.5)],
                stroke,
            ));
            p.line_segment([c + vec2(0.5, 4.0), c + vec2(6.0, 4.0)], stroke);
        }
    }
}

pub fn section_card<R>(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    border_override: Option<Color32>,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    Frame::new()
        .fill(palette.card_surface)
        .stroke(Stroke::new(1.0_f32, border_override.unwrap_or(palette.border_subtle)))
        .corner_radius(CornerRadius::same(layout.card_radius))
        .inner_margin(Margin::same(layout.card_pad.round() as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
        .inner
}

pub fn inner_bubble<R>(
    ui: &mut Ui,
    palette: &OxidePalette,
    border_override: Option<Color32>,
    corner_radius: u8,
    margin: Margin,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    Frame::new()
        .fill(palette.inner_card_surface)
        .stroke(Stroke::new(1.0_f32, border_override.unwrap_or(palette.border_subtle)))
        .corner_radius(CornerRadius::same(corner_radius))
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
        .inner
}

/// Exact fixed-height inner card so sibling metric sub-cards always line up top-to-bottom.
pub fn fixed_sub_card(
    ui: &mut Ui,
    palette: &OxidePalette,
    width: f32,
    height: f32,
    radius: u8,
    clickable: bool,
    id_salt: &str,
    add_contents: impl FnOnce(&mut Ui),
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(width, height),
        if clickable { Sense::click() } else { Sense::hover() },
    );
    let hover_t = if clickable {
        ui.ctx().animate_bool_responsive(ui.id().with(("sub_hov", id_salt)), resp.hovered())
    } else {
        0.0
    };
    let bg = lerp_color(palette.inner_card_surface, palette.pill_surface, hover_t);
    let border = lerp_color(palette.border_subtle, palette.primary, hover_t * 0.5);

    ui.painter().rect_filled(rect, CornerRadius::same(radius), bg);
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(radius), Stroke::new(1.0_f32, border), StrokeKind::Inside);

    let inner = rect.shrink2(vec2(10.0, 10.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::top_down(Align::LEFT)),
    );
    child.set_clip_rect(inner.expand(1.0));
    add_contents(&mut child);
    resp
}

pub fn card_header(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    icon: VectorIcon,
    title: &str,
    subtitle: Option<&str>,
    max_width: Option<f32>,
) {
    let icon_sz = 34.0_f32;
    let icon_gap = 10.0_f32;
    let content = |ui: &mut Ui| {
        let total_w = max_width
            .unwrap_or_else(|| ui.available_width())
            .max(100.0);
        let text_w = (total_w - icon_sz - icon_gap).max(60.0);

        // Pre-layout title (+ optional subtitle) so both icon and text column
        // are mathematically vertically centered regardless of line count.
        let title_font = bold_font(layout.header_title_size);
        let title_galley = ui.painter().layout(
            title.to_string(),
            title_font.clone(),
            palette.on_surface,
            text_w,
        );
        let sub_galley = subtitle.map(|sub| {
            ui.painter().layout(
                sub.to_string(),
                egui::FontId::proportional(layout.small_size),
                palette.on_surface_variant,
                text_w,
            )
        });
        let text_h = title_galley.size().y
            + sub_galley
                .as_ref()
                .map(|g| 2.0 + g.size().y)
                .unwrap_or(0.0);
        let row_h = icon_sz.max(text_h);
        let (row_rect, _) = ui.allocate_exact_size(vec2(total_w, row_h), Sense::hover());

        // Centered 34x34 vector icon chip
        let icon_rect = Rect::from_center_size(
            Pos2::new(row_rect.left() + icon_sz * 0.5, row_rect.center().y),
            vec2(icon_sz, icon_sz),
        );
        let p = ui.painter();
        let c = icon_rect.center();
        p.circle_filled(c, icon_sz * 0.5, with_alpha(palette.primary, 0.14));
        let fg = palette.primary;
        let stroke = Stroke::new(1.5_f32, fg);
        match icon {
            VectorIcon::Heart => {
                p.circle_filled(c + vec2(-3.2, -1.8), 3.6, fg);
                p.circle_filled(c + vec2(3.2, -1.8), 3.6, fg);
                p.add(Shape::convex_polygon(
                    vec![c + vec2(-6.5, -0.5), c + vec2(6.5, -0.5), c + vec2(0.0, 6.8)],
                    fg,
                    Stroke::NONE,
                ));
            }
            VectorIcon::Shield => {
                p.add(Shape::line(
                    vec![
                        c + vec2(0.0, -7.2),
                        c + vec2(6.0, -4.5),
                        c + vec2(5.2, 2.0),
                        c + vec2(0.0, 7.2),
                        c + vec2(-5.2, 2.0),
                        c + vec2(-6.0, -4.5),
                        c + vec2(0.0, -7.2),
                    ],
                    stroke,
                ));
            }
            VectorIcon::Palette => {
                p.circle_stroke(c, 6.8, stroke);
                p.circle_filled(c + vec2(-2.2, -2.0), 1.4, fg);
                p.circle_filled(c + vec2(2.4, -1.5), 1.4, fg);
                p.circle_filled(c + vec2(-1.5, 2.4), 1.4, fg);
            }
            VectorIcon::Bolt => {
                p.add(Shape::convex_polygon(
                    vec![
                        c + vec2(1.4, -7.5),
                        c + vec2(-4.8, 1.0),
                        c + vec2(0.2, 1.0),
                        c + vec2(-1.4, 7.5),
                        c + vec2(4.8, -1.0),
                        c + vec2(-0.2, -1.0),
                    ],
                    fg,
                    Stroke::NONE,
                ));
            }
            VectorIcon::Battery => {
                let body = Rect::from_center_size(c + vec2(0.0, 0.8), vec2(9.6, 13.0));
                p.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Inside);
                p.rect_filled(
                    Rect::from_center_size(c + vec2(0.0, -6.5), vec2(4.8, 2.2)),
                    CornerRadius::same(1),
                    fg,
                );
                p.rect_filled(body.shrink2(vec2(2.4, 3.0)), CornerRadius::same(1), fg);
            }
            VectorIcon::Terminal => {
                p.add(Shape::line(
                    vec![c + vec2(-5.8, -3.5), c + vec2(-1.5, 0.0), c + vec2(-5.8, 3.5)],
                    stroke,
                ));
                p.line_segment([c + vec2(0.5, 4.0), c + vec2(6.0, 4.0)], stroke);
            }
        }

        // Centered text column (title + optional subtitle)
        let text_left = icon_rect.right() + icon_gap;
        if let Some(sg) = sub_galley {
            let text_top = row_rect.center().y - text_h * 0.5;
            let title_h = title_galley.size().y;
            p.galley(Pos2::new(text_left, text_top), title_galley, palette.on_surface);
            p.galley(
                Pos2::new(text_left, text_top + title_h + 2.0),
                sg,
                palette.on_surface_variant,
            );
        } else if title_galley.rows.len() <= 1 {
            paint_galley_left_vcenter(
                p,
                text_left,
                row_rect.center().y,
                &title_font,
                title_galley,
                palette.on_surface,
            );
        } else {
            let text_top = row_rect.center().y - text_h * 0.5;
            p.galley(Pos2::new(text_left, text_top), title_galley, palette.on_surface);
        }
    };

    content(ui);
}

/// Returns the vertical distance from a galley's top edge to the optical midpoint
/// of uppercase glyphs (cap-height), computed from `"H"` in the same font/size.
/// Keeps single-line labels optically dead-center inside pills while locking
/// sibling labels (with or without descenders) onto the same horizontal baseline.
pub fn cap_center_offset_y(painter: &egui::Painter, font_id: &egui::FontId) -> f32 {
    let ref_galley = painter.layout_no_wrap("H".to_string(), font_id.clone(), Color32::WHITE);
    let bounds = ref_galley.mesh_bounds;
    if bounds.is_finite() && bounds.height() > 0.0 {
        bounds.center().y
    } else {
        ref_galley.size().y * 0.5
    }
}

pub fn paint_galley_centered(
    painter: &egui::Painter,
    rect: Rect,
    font_id: &egui::FontId,
    galley: std::sync::Arc<egui::Galley>,
    color: Color32,
) {
    let y_off = cap_center_offset_y(painter, font_id);
    let pos = Pos2::new(rect.center().x - galley.size().x * 0.5, rect.center().y - y_off);
    painter.galley(pos, galley, color);
}

pub fn paint_galley_left_vcenter(
    painter: &egui::Painter,
    left_x: f32,
    center_y: f32,
    font_id: &egui::FontId,
    galley: std::sync::Arc<egui::Galley>,
    color: Color32,
) {
    let y_off = cap_center_offset_y(painter, font_id);
    painter.galley(Pos2::new(left_x, center_y - y_off), galley, color);
}

pub fn paint_text_left_vcenter(
    painter: &egui::Painter,
    left_x: f32,
    center_y: f32,
    text: &str,
    font_id: egui::FontId,
    color: Color32,
) {
    let y_off = cap_center_offset_y(painter, &font_id);
    let galley = painter.layout_no_wrap(text.to_string(), font_id, color);
    painter.galley(Pos2::new(left_x, center_y - y_off), galley, color);
}

pub fn pill_badge(
    ui: &mut Ui,
    text: &str,
    bg: Color32,
    fg: Color32,
    border: Color32,
    radius: u8,
    font_size: f32,
) -> Response {
    let font = medium_font(font_size);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), fg);
    let desired = galley.size() + vec2(18.0, 10.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius), bg);
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(radius), Stroke::new(1.0_f32, border), StrokeKind::Inside);
    paint_galley_centered(ui.painter(), rect, &font, galley, fg);
    resp
}

pub fn telemetry_row_pill(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    label: &str,
    value: &str,
    value_color: Option<Color32>,
) {
    inner_bubble(
        ui,
        palette,
        Some(palette.border_subtle),
        layout.inner_radius,
        Margin::symmetric(14, 11),
        |ui| {
            let total_w = ui.available_width();
            let val_col = value_color.unwrap_or(palette.on_surface);
            let value_font = medium_font(layout.body_size);
            let label_font = egui::FontId::proportional(layout.body_size);
            let value_galley = ui.painter().layout_no_wrap(
                value.to_string(),
                value_font.clone(),
                val_col,
            );
            let label_max_w = (total_w - value_galley.size().x - 12.0).max(80.0);
            let label_galley = ui.painter().layout(
                label.to_string(),
                label_font.clone(),
                palette.on_surface_variant,
                label_max_w,
            );
            let row_h = label_galley.size().y.max(value_galley.size().y).max(18.0);
            let (row_rect, _) = ui.allocate_exact_size(vec2(total_w, row_h), Sense::hover());
            let p = ui.painter();
            let val_left = row_rect.right() - value_galley.size().x;

            if label_galley.rows.len() <= 1 {
                paint_galley_left_vcenter(
                    p,
                    row_rect.left(),
                    row_rect.center().y,
                    &label_font,
                    label_galley,
                    palette.on_surface_variant,
                );
            } else {
                p.galley(
                    Pos2::new(row_rect.left(), row_rect.center().y - label_galley.size().y * 0.5),
                    label_galley,
                    palette.on_surface_variant,
                );
            }
            paint_galley_left_vcenter(p, val_left, row_rect.center().y, &value_font, value_galley, val_col);
        },
    );
}

pub fn uniform_option_bubble(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    label: &str,
    selected: bool,
    badge_count: Option<usize>,
    width: f32,
) -> Response {
    let desired = vec2(width.max(72.0), 42.0);
    let (base_rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let sel_t = ui.ctx().animate_bool_responsive(resp.id.with("sel"), selected);
    let hover_t = ui.ctx().animate_bool_responsive(resp.id.with("hov"), resp.hovered());
    let press_t = ui.ctx().animate_bool_responsive(resp.id.with("prs"), resp.is_pointer_button_down_on());
    let scale = 1.0 - 0.03 * press_t + 0.012 * hover_t;
    let rect = Rect::from_center_size(base_rect.center(), base_rect.size() * scale);

    let bg_idle = lerp_color(palette.inner_card_surface, palette.pill_surface, hover_t);
    let bg = lerp_color(bg_idle, palette.active_pill_bg, sel_t);
    let fg = lerp_color(palette.on_surface, palette.active_pill_fg, sel_t);
    let border_idle = lerp_color(palette.border_strong, palette.primary, hover_t);
    let border = lerp_color(border_idle, palette.active_pill_bg, sel_t);

    ui.painter().rect_filled(rect, CornerRadius::same(14), bg);
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(14), Stroke::new(1.0_f32, border), StrokeKind::Inside);

    let full_text = match badge_count {
        Some(c) => format!("{label} ({c})"),
        None => label.to_string(),
    };
    // Shrink font slightly if a long label would otherwise clip on a narrow 320dp phone
    let mut font_size = layout.option_text_size;
    let max_text_w = (rect.width() - 14.0).max(40.0);
    let mut font = medium_font(font_size);
    let mut galley = ui
        .painter()
        .layout_no_wrap(full_text.clone(), font.clone(), fg);
    if galley.size().x > max_text_w {
        font_size = (font_size * (max_text_w / galley.size().x)).max(9.5);
        font = medium_font(font_size);
        galley = ui
            .painter()
            .layout_no_wrap(full_text, font.clone(), fg);
    }
    paint_galley_centered(ui.painter(), rect, &font, galley, fg);
    resp
}

pub fn action_button(
    ui: &mut Ui,
    palette: &OxidePalette,
    label: &str,
    primary_style: bool,
    height: f32,
) -> Response {
    let desired = vec2(ui.available_width(), height);
    let (base_rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let hover_t = ui.ctx().animate_bool_responsive(resp.id.with("hov"), resp.hovered());
    let press_t = ui.ctx().animate_bool_responsive(resp.id.with("prs"), resp.is_pointer_button_down_on());
    let scale = 1.0 - 0.025 * press_t + 0.008 * hover_t;
    let rect = Rect::from_center_size(base_rect.center(), base_rect.size() * scale);

    let (bg, fg, border) = if primary_style {
        let bg = lerp_color(
            palette.active_pill_bg,
            with_alpha(palette.active_pill_bg, 0.88),
            hover_t,
        );
        (bg, palette.active_pill_fg, palette.active_pill_bg)
    } else {
        let bg = lerp_color(palette.inner_card_surface, palette.pill_surface, hover_t);
        let border = lerp_color(palette.border_strong, palette.primary, hover_t * 0.6);
        (bg, palette.on_surface, border)
    };

    ui.painter().rect_filled(rect, CornerRadius::same(16), bg);
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(16), Stroke::new(1.0_f32, border), StrokeKind::Inside);

    let mut font_size = 13.0;
    let max_text_w = (rect.width() - 20.0).max(60.0);
    let mut font = medium_font(font_size);
    let mut galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), fg);
    if galley.size().x > max_text_w {
        font_size = (font_size * (max_text_w / galley.size().x)).max(10.5);
        font = medium_font(font_size);
        galley = ui
            .painter()
            .layout_no_wrap(label.to_string(), font.clone(), fg);
    }
    paint_galley_centered(ui.painter(), rect, &font, galley, fg);
    resp
}

pub fn toggle_switch_row(
    ui: &mut Ui,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    title: &str,
    subtitle: &str,
    checked: &mut bool,
) -> bool {
    let mut changed = false;
    let border = if *checked {
        with_alpha(palette.primary, 0.65)
    } else {
        palette.border_subtle
    };

    inner_bubble(
        ui,
        palette,
        Some(border),
        layout.inner_radius,
        Margin::symmetric(14, 12),
        |ui| {
            let switch_size = vec2(46.0, 26.0);
            if subtitle.is_empty() {
                // Exact vertical centering for single-line toggle rows (e.g., "Dark Mode")
                let total_w = ui.available_width();
                let (row_rect, _) = ui.allocate_exact_size(vec2(total_w, switch_size.y), Sense::hover());
                let switch_rect = Rect::from_min_size(
                    Pos2::new(row_rect.right() - switch_size.x, row_rect.top()),
                    switch_size,
                );
                let resp = ui.interact(switch_rect, ui.id().with(("tgl", title)), Sense::click());
                if resp.clicked() {
                    *checked = !*checked;
                    changed = true;
                }
                let anim_t = ui.ctx().animate_bool_responsive(resp.id, *checked);
                paint_text_left_vcenter(
                    ui.painter(),
                    row_rect.left(),
                    row_rect.center().y,
                    title,
                    medium_font(layout.body_size + 0.5),
                    palette.on_surface,
                );
                let track_color = lerp_color(palette.pill_surface, palette.primary, anim_t);
                ui.painter()
                    .rect_filled(switch_rect, CornerRadius::same(13), track_color);
                let knob_x = egui::lerp((switch_rect.left() + 13.0)..=(switch_rect.right() - 13.0), anim_t);
                let knob_center = Pos2::new(knob_x, switch_rect.center().y);
                let knob_color = lerp_color(palette.on_surface_variant, palette.active_pill_fg, anim_t);
                ui.painter().circle_filled(knob_center, 9.5, knob_color);
            } else {
                let total_w = ui.available_width();
                let text_width = (total_w - switch_size.x - 12.0).max(110.0);
                let title_galley = ui.painter().layout(
                    title.to_string(),
                    medium_font(layout.body_size + 0.5),
                    palette.on_surface,
                    text_width,
                );
                let sub_galley = ui.painter().layout(
                    subtitle.to_string(),
                    egui::FontId::proportional(layout.small_size),
                    palette.on_surface_variant,
                    text_width,
                );
                let text_h = title_galley.size().y + 2.0 + sub_galley.size().y;
                let row_h = switch_size.y.max(text_h);
                let (row_rect, _) = ui.allocate_exact_size(vec2(total_w, row_h), Sense::hover());

                let text_top = row_rect.center().y - text_h * 0.5;
                let title_h = title_galley.size().y;
                ui.painter().galley(
                    Pos2::new(row_rect.left(), text_top),
                    title_galley,
                    palette.on_surface,
                );
                ui.painter().galley(
                    Pos2::new(row_rect.left(), text_top + title_h + 2.0),
                    sub_galley,
                    palette.on_surface_variant,
                );

                let switch_rect = Rect::from_center_size(
                    Pos2::new(row_rect.right() - switch_size.x * 0.5, row_rect.center().y),
                    switch_size,
                );
                let resp = ui.interact(switch_rect, ui.id().with(("tgl", title)), Sense::click());
                if resp.clicked() {
                    *checked = !*checked;
                    changed = true;
                }
                let anim_t = ui.ctx().animate_bool_responsive(resp.id, *checked);
                let track_color = lerp_color(palette.pill_surface, palette.primary, anim_t);
                ui.painter()
                    .rect_filled(switch_rect, CornerRadius::same(13), track_color);
                let knob_x = egui::lerp((switch_rect.left() + 13.0)..=(switch_rect.right() - 13.0), anim_t);
                let knob_center = Pos2::new(knob_x, switch_rect.center().y);
                let knob_color = lerp_color(palette.on_surface_variant, palette.active_pill_fg, anim_t);
                ui.painter().circle_filled(knob_center, 9.5, knob_color);
            }
        },
    );

    changed
}

/// Smooth circular arc with rounded caps.
pub fn draw_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_deg: f32,
    sweep_deg: f32,
    stroke: Stroke,
) {
    if sweep_deg.abs() < 0.5 {
        return;
    }
    let segments = ((sweep_deg.abs() / 3.0).ceil() as usize).max(4);
    let mut points = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let angle = (start_deg + sweep_deg * t).to_radians();
        points.push(Pos2::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        ));
    }

    if let Some(&first) = points.first() {
        painter.circle_filled(first, stroke.width * 0.5, stroke.color);
    }
    if let Some(&last) = points.last() {
        painter.circle_filled(last, stroke.width * 0.5, stroke.color);
    }
    painter.add(Shape::line(points, stroke));
}

/// Smoothly expands/collapses vertical content with fade & clip.
pub fn animated_reveal(
    ui: &mut Ui,
    id_salt: &str,
    visible: bool,
    duration_secs: f32,
    add_contents: impl FnOnce(&mut Ui),
) {
    let id = ui.id().with(("anim_reveal", id_salt));
    let t = ui.ctx().animate_bool_with_time(id, visible, duration_secs);
    if t <= 0.005 {
        return;
    }
    let eased = 1.0 - (1.0 - t).powi(3);
    let height_id = id.with("full_h");
    let cached_h: f32 = ui
        .ctx()
        .data(|d| d.get_temp::<f32>(height_id))
        .unwrap_or(0.0);

    let clip_origin = ui.cursor().min;
    if t >= 0.995 {
        let resp = ui.scope(|ui| {
            add_contents(ui);
        });
        let full_h = resp.response.rect.height();
        ui.ctx().data_mut(|d| d.insert_temp(height_id, full_h));
    } else {
        let mut child_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    clip_origin,
                    vec2(ui.available_width(), if cached_h > 0.0 { cached_h } else { 2000.0 }),
                ))
                .layout(*ui.layout()),
        );
        child_ui.multiply_opacity(eased);
        let full_h = {
            let start_y = child_ui.cursor().min.y;
            add_contents(&mut child_ui);
            let measured = (child_ui.min_rect().bottom() - start_y).max(0.0);
            ui.ctx().data_mut(|d| d.insert_temp(height_id, measured));
            measured
        };
        let visible_h = (full_h * eased).max(0.0);
        let (_, _) = ui.allocate_exact_size(vec2(ui.available_width(), visible_h), Sense::hover());
    }
}

/// Floating frosted pill bottom bar positioned safely above every phone's gesture or 3-button nav bar.
pub fn floating_bottom_bar(
    ctx: &egui::Context,
    palette: &OxidePalette,
    layout: &ResponsiveLayout,
    current_tab: OxideTab,
    pill_pos: f32,
    on_select: &mut Option<OxideTab>,
) {
    let bar_width = layout.bottom_bar_width;
    let bar_height = layout.bottom_bar_height;

    egui::Area::new(egui::Id::new("oxide_floating_bottom_nav"))
        .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -layout.bottom_bar_margin))
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let (bar_rect, bar_resp) =
                ui.allocate_exact_size(Vec2::new(bar_width, bar_height), Sense::drag());

            // Horizontal swipe gesture across the pill bar to switch tabs
            let drag_id = ui.id().with("nav_bar_drag_accum");
            if bar_resp.dragged() {
                let acc: f32 = ui.ctx().data(|d| d.get_temp(drag_id)).unwrap_or(0.0)
                    + bar_resp.drag_delta().x;
                ui.ctx().data_mut(|d| d.insert_temp(drag_id, acc));
            }
            if bar_resp.drag_stopped() {
                let acc: f32 = ui.ctx().data(|d| d.get_temp(drag_id)).unwrap_or(0.0);
                ui.ctx().data_mut(|d| d.insert_temp(drag_id, 0.0_f32));
                let idx = current_tab.index();
                if acc < -48.0 && idx < OxideTab::ALL.len() - 1 {
                    *on_select = Some(OxideTab::from_index(idx + 1));
                } else if acc > 48.0 && idx > 0 {
                    *on_select = Some(OxideTab::from_index(idx - 1));
                }
            }

            let painter = ui.painter();
            let bar_radius = (bar_height * 0.5).round().clamp(24.0, 36.0) as u8;
            let bar_cr = CornerRadius::same(bar_radius);

            painter.rect_filled(
                bar_rect.translate(vec2(0.0, 4.0)),
                bar_cr,
                Color32::from_rgba_unmultiplied(0, 0, 0, if palette.is_dark { 115 } else { 36 }),
            );
            painter.rect_filled(bar_rect, bar_cr, palette.glass_bar_bg);
            painter.rect_stroke(
                bar_rect,
                bar_cr,
                Stroke::new(1.1_f32, palette.glass_bar_border),
                StrokeKind::Inside,
            );

            let pad = (bar_height * 0.088).clamp(4.0, 6.5);
            let inner = bar_rect.shrink2(vec2(pad, pad));
            let tab_w = inner.width() / OxideTab::ALL.len() as f32;
            let pill_radius = ((inner.height() - 2.0) * 0.5).round().clamp(18.0, 30.0) as u8;
            let pill_cr = CornerRadius::same(pill_radius);

            let pill_x = inner.left() + pill_pos.clamp(0.0, (OxideTab::ALL.len() - 1) as f32) * tab_w;
            let active_rect = Rect::from_min_size(
                Pos2::new(pill_x, inner.top()),
                vec2(tab_w, inner.height()),
            )
            .shrink(1.0);
            painter.rect_filled(active_rect, pill_cr, palette.active_pill_bg);

            // Keep every tab label at one uniform font size that fits comfortably inside its pill
            // even with 5 tabs on narrow 320-360dp phones.
            let mut label_size = (bar_height * 0.212).clamp(10.5, 14.2);
            let max_label_w = (tab_w - 10.0).max(36.0);
            for tab in OxideTab::ALL {
                let measured = painter
                    .layout_no_wrap(tab.label().to_string(), medium_font(label_size), Color32::WHITE)
                    .size()
                    .x;
                if measured > max_label_w {
                    label_size = (label_size * (max_label_w / measured)).max(9.0);
                }
            }
            for (i, tab) in OxideTab::ALL.into_iter().enumerate() {
                let tab_rect = Rect::from_min_size(
                    Pos2::new(inner.left() + i as f32 * tab_w, inner.top()),
                    vec2(tab_w, inner.height()),
                );
                let id = ui.id().with(("bottom_tab", i));
                let resp = ui.interact(tab_rect, id, Sense::click());
                if resp.clicked() {
                    *on_select = Some(tab);
                }

                let proximity = (1.0 - (pill_pos - i as f32).abs()).clamp(0.0, 1.0);
                let fg = lerp_color(palette.on_surface, palette.active_pill_fg, proximity);

                if proximity < 0.2 && resp.hovered() {
                    painter.rect_filled(
                        tab_rect.shrink(1.0),
                        pill_cr,
                        with_alpha(palette.on_surface, 0.08),
                    );
                }

                let nav_font = medium_font(label_size);
                let galley = painter.layout_no_wrap(
                    tab.label().to_string(),
                    nav_font.clone(),
                    fg,
                );
                paint_galley_centered(painter, tab_rect, &nav_font, galley, fg);
            }
        });
}

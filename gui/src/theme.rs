// New in VI OpenWorld Radio, written by an AI (Claude).

//! The look: near-black and deep purple, with the blue-to-gold run of the game's "VI" for accents.
use eframe::egui::{self, epaint::Vertex, Color32, CornerRadius, Mesh, Pos2, Rect, Stroke};

pub const BG: Color32 = Color32::from_rgb(0x0b, 0x02, 0x12);
pub const PANEL: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
pub const DEEP: Color32 = Color32::from_rgb(0x33, 0x00, 0x53);
pub const PLUM: Color32 = Color32::from_rgb(0x75, 0x00, 0x7c);
pub const PURPLE: Color32 = Color32::from_rgb(0x75, 0x3d, 0xc4);
pub const BLUE: Color32 = Color32::from_rgb(0x55, 0x60, 0xd3);
pub const MAGENTA: Color32 = Color32::from_rgb(0xd0, 0x2d, 0xce);
pub const PINK: Color32 = Color32::from_rgb(0xed, 0x47, 0xb7);
pub const ROSE: Color32 = Color32::from_rgb(0xef, 0x69, 0x96);
pub const PEACH: Color32 = Color32::from_rgb(0xf2, 0x96, 0x71);
pub const GOLD: Color32 = Color32::from_rgb(0xef, 0xb6, 0x00);
pub const TEXT: Color32 = Color32::from_rgb(0xf4, 0xee, 0xf8);
pub const DIM: Color32 = Color32::from_rgb(0xb3, 0xa4, 0xc2);
pub const GOOD: Color32 = Color32::from_rgb(0x6e, 0xdb, 0x9c);
pub const BAD: Color32 = PEACH;

const RUN: [Color32; 7] = [BLUE, PURPLE, MAGENTA, PINK, ROSE, PEACH, GOLD];

/// The gradient, left to right, over `rect`.
pub fn gradient(painter: &egui::Painter, rect: Rect) {
    let mut mesh = Mesh::default();
    let n = RUN.len() - 1;
    for (i, c) in RUN.iter().enumerate() {
        let x = rect.left() + rect.width() * i as f32 / n as f32;
        for y in [rect.top(), rect.bottom()] { mesh.vertices.push(Vertex { pos: Pos2::new(x, y), uv: egui::epaint::WHITE_UV, color: *c }); }
    }
    for i in 0..n as u32 {
        let a = i * 2;
        mesh.indices.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
    }
    painter.add(mesh);
}

pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = BG;
    v.extreme_bg_color = PANEL;
    v.faint_bg_color = Color32::from_rgb(0x17, 0x04, 0x24);
    v.override_text_color = Some(TEXT);
    v.weak_text_color = Some(DIM);
    v.hyperlink_color = PEACH;
    v.selection.bg_fill = PURPLE;
    v.selection.stroke = Stroke::new(1.0, PINK);
    let w = &mut v.widgets;
    for (state, fill, line) in [(&mut w.inactive, DEEP, DEEP), (&mut w.hovered, PLUM, PINK), (&mut w.active, PURPLE, GOLD), (&mut w.open, PLUM, PINK)] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, line);
        state.fg_stroke = Stroke::new(1.5, TEXT);
        state.corner_radius = CornerRadius::same(6);
    }
    w.noninteractive.bg_stroke = Stroke::new(1.0, DEEP);
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(10.0, 4.0);
    });
}

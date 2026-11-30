//! Réplica do bloco do Aura FL240: anel do fan, anel da bomba e dígitos XX.X.

use eframe::egui::{
    self, emath::Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke,
    Ui, Vec2,
};

const FAN: Color32 = Color32::from_rgb(80, 224, 255);
const PUMP: Color32 = Color32::from_rgb(46, 130, 255);
const DIM: Color32 = Color32::from_rgb(16, 36, 52);
const DIGIT: Color32 = Color32::from_rgb(236, 251, 255);
const HOT: Color32 = Color32::from_rgb(255, 176, 72);

pub struct FaceView {
    pub temp_c: f32,
    pub fan_pct: u8,
    pub pump_pct: u8,
    pub hot: bool,
}

pub fn show(ui: &mut Ui, view: &FaceView) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(440.0, 520.0), Sense::hover());
    paint(ui.painter(), rect, view);
    rect
}

fn paint(painter: &Painter, rect: Rect, view: &FaceView) {
    let center = rect.center();
    let housing = Rect::from_center_size(center, Vec2::new(400.0, 400.0));
    painter.rect_filled(
        housing,
        CornerRadius::same(72),
        Color32::from_rgb(18, 22, 30),
    );
    painter.rect_stroke(
        housing,
        CornerRadius::same(72),
        Stroke::new(2.0_f32, Color32::from_rgb(48, 56, 70)),
        egui::StrokeKind::Inside,
    );

    let screen = Rect::from_center_size(center, Vec2::new(300.0, 300.0));
    painter.rect_filled(screen, CornerRadius::same(28), Color32::from_rgb(5, 9, 16));

    let fan_on = with_alpha(FAN, 230);
    let pump_on = with_alpha(PUMP, 230);
    ring(
        painter,
        center,
        132.0,
        146.0,
        view.fan_pct,
        fan_on,
        with_alpha(FAN, 28),
    );
    ring(
        painter,
        center,
        112.0,
        124.0,
        view.pump_pct,
        pump_on,
        with_alpha(PUMP, 28),
    );
    ticks(painter, center, 156.0);

    painter.text(
        center + Vec2::new(0.0, -78.0),
        Align2::CENTER_CENTER,
        "FAN RPM",
        FontId::proportional(13.0),
        with_alpha(FAN, 210),
    );
    painter.text(
        center + Vec2::new(0.0, 78.0),
        Align2::CENTER_CENTER,
        "PUMP RPM",
        FontId::proportional(13.0),
        with_alpha(PUMP, 220),
    );

    let color = if view.hot { HOT } else { DIGIT };
    digits(painter, center + Vec2::new(0.0, -6.0), view.temp_c, color);
    painter.text(
        center + Vec2::new(0.0, 48.0),
        Align2::CENTER_CENTER,
        "TEMP",
        FontId::proportional(16.0),
        with_alpha(color, 180),
    );
}

fn ring(
    painter: &Painter,
    center: Pos2,
    inner: f32,
    outer: f32,
    pct: u8,
    on: Color32,
    off: Color32,
) {
    let steps = 20;
    let gap = 0.045_f32;
    let sweep = std::f32::consts::TAU / steps as f32;
    let lit = u32::from(pct.min(100)) / 5;
    for i in 0..steps {
        let a0 = -std::f32::consts::FRAC_PI_2 + i as f32 * sweep + gap;
        let a1 = a0 + sweep - gap * 2.0;
        let color = if (i as u32) < lit { on } else { off };
        painter.add(Shape::convex_polygon(
            band(center, inner, outer, a0, a1),
            color,
            Stroke::NONE,
        ));
    }
}

fn band(center: Pos2, inner: f32, outer: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let n = 6;
    let mut pts = Vec::with_capacity((n + 1) * 2);
    for i in 0..=n {
        let a = a0 + (a1 - a0) * (i as f32 / n as f32);
        pts.push(center + Vec2::new(a.cos(), a.sin()) * outer);
    }
    for i in (0..=n).rev() {
        let a = a0 + (a1 - a0) * (i as f32 / n as f32);
        pts.push(center + Vec2::new(a.cos(), a.sin()) * inner);
    }
    pts
}

fn ticks(painter: &Painter, center: Pos2, radius: f32) {
    for mark in [0, 20, 40, 60, 80] {
        let a = -std::f32::consts::FRAC_PI_2 + (mark as f32 / 100.0) * std::f32::consts::TAU;
        let pos = center + Vec2::new(a.cos(), a.sin()) * radius;
        painter.text(
            pos,
            Align2::CENTER_CENTER,
            format!("{mark}"),
            FontId::monospace(11.0),
            Color32::from_rgb(120, 150, 170),
        );
    }
}

fn digits(painter: &Painter, center: Pos2, temp_c: f32, color: Color32) {
    let val = (temp_c.clamp(0.0, 99.9) * 10.0).round() as u32;
    let nums = [
        (val / 100) as u8,
        ((val % 100) / 10) as u8,
        (val % 10) as u8,
    ];
    let w = 46.0;
    let h = 78.0;
    let gap = 16.0;
    let total = w * 3.0 + gap * 2.0 + 14.0;
    let origin = center - Vec2::new(total / 2.0, h / 2.0);
    for (i, n) in nums.iter().enumerate() {
        let x = origin.x + i as f32 * (w + gap) + if i == 2 { 14.0 } else { 0.0 };
        digit(painter, Pos2::new(x, origin.y), w, h, *n, color);
    }
    let dot = Pos2::new(origin.x + 2.0 * (w + gap) + 2.0, origin.y + h - 8.0);
    painter.circle_filled(dot, 4.5, color);
}

fn digit(painter: &Painter, origin: Pos2, w: f32, h: f32, n: u8, on: Color32) {
    // bits: 0=a top, 1=b upper right, 2=c lower right, 3=d bottom, 4=e lower left, 5=f upper left, 6=g mid
    let mask = match n {
        0 => 0b011_1111,
        1 => 0b000_0110,
        2 => 0b101_1011,
        3 => 0b100_1111,
        4 => 0b110_0110,
        5 => 0b110_1101,
        6 => 0b111_1101,
        7 => 0b000_0111,
        8 => 0b111_1111,
        9 => 0b110_1111,
        _ => 0,
    };
    let off = with_alpha(DIM, 180);
    let t = (h * 0.08).clamp(4.0, 8.0);
    let mid_y = origin.y + h / 2.0;
    let segs: [(bool, Pos2, Pos2); 7] = [
        (
            mask & 1 != 0,
            Pos2::new(origin.x + 6.0, origin.y + t),
            Pos2::new(origin.x + w - 6.0, origin.y + t),
        ),
        (
            mask & 2 != 0,
            Pos2::new(origin.x + w - t, origin.y + 8.0),
            Pos2::new(origin.x + w - t, mid_y - 4.0),
        ),
        (
            mask & 4 != 0,
            Pos2::new(origin.x + w - t, mid_y + 4.0),
            Pos2::new(origin.x + w - t, origin.y + h - 8.0),
        ),
        (
            mask & 8 != 0,
            Pos2::new(origin.x + 6.0, origin.y + h - t),
            Pos2::new(origin.x + w - 6.0, origin.y + h - t),
        ),
        (
            mask & 16 != 0,
            Pos2::new(origin.x + t, mid_y + 4.0),
            Pos2::new(origin.x + t, origin.y + h - 8.0),
        ),
        (
            mask & 32 != 0,
            Pos2::new(origin.x + t, origin.y + 8.0),
            Pos2::new(origin.x + t, mid_y - 4.0),
        ),
        (
            mask & 64 != 0,
            Pos2::new(origin.x + 6.0, mid_y),
            Pos2::new(origin.x + w - 6.0, mid_y),
        ),
    ];
    for (lit, a, b) in segs {
        let color = if lit { on } else { off };
        if lit {
            painter.line_segment([a, b], Stroke::new(t + 3.0, with_alpha(color, 40)));
        }
        painter.line_segment([a, b], Stroke::new(t, color));
    }
}

fn with_alpha(color: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

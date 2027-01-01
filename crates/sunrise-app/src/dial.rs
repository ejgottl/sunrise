//! Round controls for the wind: a compass, and a gauge like a speedometer.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Response, Sense, Shape, Stroke, Ui, Vec2};
use std::f64::consts::{PI, TAU};

const SIZE: f32 = 116.0;
/// The gauge runs clockwise from lower left to lower right.
const GAUGE_START: f64 = -0.75 * PI;
const GAUGE_SWEEP: f64 = 1.5 * PI;
const NEEDLE: Color32 = Color32::from_rgb(240, 130, 40);

/// Unit vector on screen, for an angle clockwise from straight up.
fn direction(angle: f64) -> Vec2 {
    egui::vec2(angle.sin() as f32, -angle.cos() as f32)
}

/// Draws the empty dial. Also returns the pointer's angle, clockwise from straight up, while it is
/// being turned.
fn face(ui: &mut Ui) -> (Response, Pos2, f32, Option<f64>) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SIZE), Sense::click_and_drag());
    let (centre, radius) = (rect.center(), 0.5 * SIZE - 2.0);
    let style = *ui.style().interact(&response);
    ui.painter().circle(
        centre,
        radius,
        ui.visuals().extreme_bg_color,
        style.bg_stroke,
    );
    let turned = (response.dragged() || response.clicked())
        .then(|| response.interact_pointer_pos())
        .flatten()
        .map(|p| p - centre)
        .filter(|v| v.length() > 6.0) // too close to the middle to have a direction
        .map(|v| f64::from(v.x).atan2(-f64::from(v.y)));
    (response, centre, radius, turned)
}

fn tick(ui: &Ui, centre: Pos2, radius: f32, angle: f64, length: f32) {
    let d = direction(angle);
    let stroke = Stroke::new(1.0, ui.visuals().weak_text_color());
    ui.painter().line_segment(
        [centre + d * (radius - length), centre + d * radius],
        stroke,
    );
}

fn arrow(ui: &Ui, from: Pos2, to: Pos2) {
    let along = (to - from).normalized();
    let neck = to - along * 11.0;
    ui.painter()
        .line_segment([from, neck], Stroke::new(3.0, NEEDLE));
    let side = along.rot90() * 6.0;
    ui.painter().add(Shape::convex_polygon(
        vec![to, neck + side, neck - side],
        NEEDLE,
        Stroke::NONE,
    ));
}

/// A compass for where the wind comes from, in whole degrees clockwise from north. The arrow points
/// the way the wind blows.
pub fn compass(ui: &mut Ui, from_deg: &mut f64) -> Response {
    let (response, centre, radius, turned) = face(ui);
    if let Some(angle) = turned {
        *from_deg = angle.to_degrees().rem_euclid(360.0).round() % 360.0;
    }
    for i in 0..16 {
        let angle = TAU * f64::from(i) / 16.0;
        tick(
            ui,
            centre,
            radius,
            angle,
            if i % 2 == 0 { 5.0 } else { 3.0 },
        );
    }
    for (i, name) in ["N", "E", "S", "W"].iter().enumerate() {
        let at = centre + direction(0.25 * TAU * i as f64) * (radius - 13.0);
        ui.painter().text(
            at,
            Align2::CENTER_CENTER,
            name,
            FontId::proportional(12.0),
            ui.visuals().text_color(),
        );
    }
    let d = direction(from_deg.to_radians());
    arrow(
        ui,
        centre + d * (radius - 21.0),
        centre - d * (radius - 21.0),
    );
    response
}

/// Where the pointer is on the gauge, from 0 to 1. Across the gap at the bottom it stays at the end
/// it came from. A drag cannot cross the gap, but a click can go anywhere.
fn gauge_part(angle: f64, before: f64, dragging: bool) -> f64 {
    let part = (angle - GAUGE_START) / GAUGE_SWEEP;
    if !(0.0..=1.0).contains(&part) || dragging && (part - before).abs() > 0.7 {
        before.round()
    } else {
        part
    }
}

/// A gauge from 0 to `max`, in steps of 0.1.
pub fn gauge(ui: &mut Ui, value: &mut f64, max: f64, unit: &str) -> Response {
    let (response, centre, radius, turned) = face(ui);
    // Where a drag starts is free to choose, like a click.
    let dragging = response.dragged() && !response.drag_started();
    if let Some(angle) = turned {
        *value = (max * gauge_part(angle, *value / max, dragging) * 10.0).round() / 10.0;
    }
    let angle = |v: f64| GAUGE_START + GAUGE_SWEEP * v / max;
    for i in 0..=max as u32 {
        let v = f64::from(i);
        tick(
            ui,
            centre,
            radius,
            angle(v),
            if i % 2 == 0 { 6.0 } else { 3.0 },
        );
        if i % 2 == 0 {
            ui.painter().text(
                centre + direction(angle(v)) * (radius - 14.0),
                Align2::CENTER_CENTER,
                i,
                FontId::proportional(11.0),
                ui.visuals().text_color(),
            );
        }
    }
    let tip = centre + direction(angle(*value)) * (radius - 22.0);
    ui.painter()
        .line_segment([centre, tip], Stroke::new(3.0, NEEDLE));
    ui.painter().circle_filled(centre, 4.0, NEEDLE);
    ui.painter().text(
        centre + egui::vec2(0.0, radius - 14.0),
        Align2::CENTER_CENTER,
        unit,
        FontId::proportional(11.0),
        ui.visuals().weak_text_color(),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gauge_does_not_jump_across_the_gap() {
        assert_eq!(gauge_part(0.0, 0.4, true), 0.5);
        assert_eq!(gauge_part(PI, 0.95, true), 1.0);
        assert_eq!(gauge_part(-PI, 0.05, true), 0.0);
        // Past the gap and up the other side.
        assert_eq!(gauge_part(-0.7 * PI, 1.0, true), 1.0);
        assert_eq!(gauge_part(0.7 * PI, 0.0, true), 0.0);
    }

    #[test]
    fn a_click_sets_the_gauge_from_anywhere() {
        assert_eq!(gauge_part(0.75 * PI, 0.125, false), 1.0);
        assert_eq!(gauge_part(-0.75 * PI, 0.9, false), 0.0);
    }
}

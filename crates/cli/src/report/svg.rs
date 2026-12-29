//! Inline SVG cost plots for 1-variable measurement series.

use std::fmt::Write as _;

const WIDTH: f64 = 560.0;
const HEIGHT: f64 = 220.0;
const PAD_LEFT: f64 = 68.0;
const PAD_RIGHT: f64 = 20.0;
const PAD_TOP: f64 = 16.0;
const PAD_BOTTOM: f64 = 34.0;

/// Linear axis bounds for plotting.
struct Bounds {
    x_min: f64,
    x_max: f64,
    y_max: f64,
}

impl Bounds {
    fn of(current: &[(f64, f64)], baseline: &[(f64, f64)]) -> Option<Self> {
        let all = current.iter().chain(baseline);
        let (mut x_min, mut x_max, mut y_max) = (f64::INFINITY, f64::NEG_INFINITY, 0.0_f64);
        for &(x, y) in all {
            x_min = x_min.min(x);
            x_max = x_max.max(x);
            y_max = y_max.max(y);
        }
        if !x_min.is_finite() || !x_max.is_finite() {
            return None;
        }
        let x_max = if (x_max - x_min).abs() < f64::EPSILON {
            x_min + 1.0
        } else {
            x_max
        };
        let y_max = if y_max <= 0.0 { 1.0 } else { y_max * 1.08 };
        Some(Self {
            x_min,
            x_max,
            y_max,
        })
    }

    fn map_x(&self, x: f64) -> f64 {
        let plot_w = WIDTH - PAD_LEFT - PAD_RIGHT;
        PAD_LEFT + ((x - self.x_min) / (self.x_max - self.x_min)) * plot_w
    }

    fn map_y(&self, y: f64) -> f64 {
        let plot_h = HEIGHT - PAD_TOP - PAD_BOTTOM;
        PAD_TOP + (1.0 - (y / self.y_max)) * plot_h
    }
}

/// Renders an inline SVG plot for a 1-variable series, with optional baseline and split markers.
pub(super) fn plot(
    x_label: &str,
    current: &[(f64, f64)],
    baseline: &[(f64, f64)],
    splits: &[f64],
    half: Option<f64>,
) -> String {
    let Some(bounds) = Bounds::of(current, baseline) else {
        return String::new();
    };
    let mut out = format!(
        "<svg class=\"chart\" viewBox=\"0 0 {WIDTH} {HEIGHT}\" role=\"img\" aria-label=\"Cost over {}\">\n",
        escape(x_label)
    );
    draw_grid(&mut out, &bounds, x_label);
    draw_splits(&mut out, &bounds, splits);
    if let Some(half) = half
        && half >= bounds.x_min
        && half <= bounds.x_max
    {
        draw_half(&mut out, &bounds, half);
    }
    if !baseline.is_empty() {
        draw_series(&mut out, &bounds, baseline, "baseline", 2.5);
    }
    draw_series(&mut out, &bounds, current, "current", 3.5);
    out.push_str("</svg>\n");
    out
}

fn draw_grid(out: &mut String, bounds: &Bounds, x_label: &str) {
    let right = WIDTH - PAD_RIGHT;
    let bottom = HEIGHT - PAD_BOTTOM;
    for step in 0..=4 {
        let frac = f64::from(step) / 4.0;
        let y_val = bounds.y_max * frac;
        let y = bounds.map_y(y_val);
        _ = writeln!(
            out,
            "  <line class=\"grid\" x1=\"{PAD_LEFT:.1}\" y1=\"{y:.1}\" x2=\"{right:.1}\" y2=\"{y:.1}\"/>"
        );
        _ = writeln!(
            out,
            "  <text class=\"tick\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>",
            PAD_LEFT - 6.0,
            y + 3.5,
            compact(y_val)
        );
    }
    _ = writeln!(
        out,
        "  <text class=\"tick\" x=\"{PAD_LEFT:.1}\" y=\"{:.1}\">{}</text>",
        bottom + 16.0,
        compact(bounds.x_min)
    );
    _ = writeln!(
        out,
        "  <text class=\"tick\" x=\"{right:.1}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>",
        bottom + 16.0,
        compact(bounds.x_max)
    );
    _ = writeln!(
        out,
        "  <text class=\"axis-label\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text>",
        f64::midpoint(PAD_LEFT, right),
        HEIGHT - 4.0,
        escape(x_label)
    );
}

fn draw_splits(out: &mut String, bounds: &Bounds, splits: &[f64]) {
    let bottom = HEIGHT - PAD_BOTTOM;
    for &split in splits {
        let x = bounds.map_x(split);
        _ = writeln!(
            out,
            "  <line class=\"split\" x1=\"{x:.1}\" y1=\"{PAD_TOP:.1}\" x2=\"{x:.1}\" y2=\"{bottom:.1}\"/>"
        );
    }
}

fn draw_half(out: &mut String, bounds: &Bounds, half: f64) {
    let bottom = HEIGHT - PAD_BOTTOM;
    let x = bounds.map_x(half);
    _ = writeln!(
        out,
        "  <line class=\"half\" x1=\"{x:.1}\" y1=\"{PAD_TOP:.1}\" x2=\"{x:.1}\" y2=\"{bottom:.1}\"/>"
    );
    _ = writeln!(
        out,
        "  <text class=\"half-label\" x=\"{:.1}\" y=\"{:.1}\">n&#189;={}</text>",
        (x + 4.0).min(WIDTH - PAD_RIGHT - 48.0),
        PAD_TOP + 12.0,
        compact(half)
    );
}

fn draw_series(out: &mut String, bounds: &Bounds, series: &[(f64, f64)], class: &str, radius: f64) {
    let mut points = String::new();
    for &(x, y) in series {
        _ = write!(points, "{:.1},{:.1} ", bounds.map_x(x), bounds.map_y(y));
    }
    _ = writeln!(
        out,
        "  <polyline class=\"line-{class}\" fill=\"none\" points=\"{}\"/>",
        points.trim_end()
    );
    for &(x, y) in series {
        _ = writeln!(
            out,
            "  <circle class=\"dot-{class}\" cx=\"{:.1}\" cy=\"{:.1}\" r=\"{radius:.1}\"><title>({},{})</title></circle>",
            bounds.map_x(x),
            bounds.map_y(y),
            compact(x),
            compact(y)
        );
    }
}

fn compact(value: f64) -> String {
    let abs = value.abs();
    if abs >= 1_000_000.0 {
        format!("{:.1}M", value / 1_000_000.0)
    } else if abs >= 1_000.0 {
        format!("{:.1}k", value / 1_000.0)
    } else if (value - value.round()).abs() < 1e-6 {
        format!("{:.0}", value.round())
    } else {
        format!("{value:.1}")
    }
}

pub(super) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

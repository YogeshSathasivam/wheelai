//! Orbit's menu-bar glyph, which shows what WheelAI is doing: a wedge hopping round a dimmed ring
//! while an action runs, a check for a moment when it lands, closed eyes while paused.
use crate::State;
use crate::workflow::Stage;
use rune::TrayIcon;
use std::sync::OnceLock;
use std::time::Duration;

/// The menu bar's picture of Orbit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glyph {
    Idle,
    /// Working, with wedge `n` (clockwise from the top) lit.
    Busy(u8),
    /// The text was replaced: a check in place of the eyes.
    Done,
    Paused,
}
/// Pixels across, for a 22-point menu bar at 2×.
const PX: usize = 44;
/// The bitmaps drawn for the menu bar or tray. Windows picks the one for its small-icon size,
/// 16 px at 100 % to 32 px at 200 %, and doesn't scale it.
const SIZES: &[usize] = if cfg!(windows) {
    &[16, 20, 24, 32]
} else {
    &[PX]
};
/// How long each wedge stays lit while working: once round the ring a second.
const HOP: u128 = 125;
/// How long the check shows after a rewrite lands.
const CHECK: Duration = Duration::from_millis(2500);

/// The glyph's pixels, `px` square: drawn on a 24-point grid and smoothed by sampling each pixel
/// 16 times. In Orbit's teal; macOS and Windows draw it as a template, from its alpha alone, so
/// dimmed parts are drawn fainter rather than in a colour. Tray sizes dim less, so the hop still
/// reads at 16 px.
pub fn pixels(px: usize, g: Glyph) -> Vec<u8> {
    const SS: usize = 4;
    let unit = 24. / px as f32;
    let dim = if px <= 32 { 0.4 } else { 0.32 };
    let mut out = Vec::with_capacity(px * px * 4);
    for y in 0..px {
        for x in 0..px {
            let mut ink = 0.;
            for sy in 0..SS {
                for sx in 0..SS {
                    let gx = (x as f32 + (sx as f32 + 0.5) / SS as f32) * unit;
                    let gy = (y as f32 + (sy as f32 + 0.5) / SS as f32) * unit;
                    ink += inked(gx, gy, g, dim);
                }
            }
            out.extend([26, 156, 130, (ink * 255. / (SS * SS) as f32) as u8]);
        }
    }
    out
}
/// How strongly a point of the 24-point grid is inked, from 0 to 1, with unlit wedges at `dim`.
/// A wedge is an arc of radius 8 spanning 10°, 3.4 thick with round ends, which leaves a clear
/// gap between wedges.
fn inked(x: f32, y: f32, g: Glyph, dim: f32) -> f32 {
    let face = match g {
        Glyph::Done => near_path(x, y, &[(9.3, 12.1), (11.3, 14.1), (15., 10.2)]) <= 0.95,
        Glyph::Paused => [10., 14.]
            .iter()
            .any(|cx| (x - cx).abs() <= 1.6 && (y - 12.2).abs() <= 0.65),
        _ => [10., 14.].iter().any(|cx| (x - cx).hypot(y - 11.8) <= 1.45),
    };
    if face {
        return 1.;
    }
    let (dx, dy) = (x - 12., y - 12.);
    // Degrees clockwise from the top, as the wedges are laid out.
    let a = dx.atan2(-dy).to_degrees();
    let k = (a / 45.).round();
    let off = a - k * 45.;
    let on = if off.abs() <= 5. {
        (dx.hypot(dy) - 8.).abs() <= 1.7
    } else {
        let end = (k * 45. + 5f32.copysign(off)).to_radians();
        (x - 12. - 8. * end.sin()).hypot(y - 12. + 8. * end.cos()) <= 1.7
    };
    if !on {
        return 0.;
    }
    let wedge = (k as i32).rem_euclid(8) as u8;
    match g {
        Glyph::Busy(lit) if lit != wedge => dim,
        Glyph::Paused => 0.5,
        _ => 1.,
    }
}
/// The distance from a point to a polyline.
fn near_path(x: f32, y: f32, pts: &[(f32, f32)]) -> f32 {
    pts.windows(2)
        .map(|w| {
            let ((ax, ay), (bx, by)) = (w[0], w[1]);
            let (vx, vy) = (bx - ax, by - ay);
            let t = (((x - ax) * vx + (y - ay) * vy) / (vx * vx + vy * vy)).clamp(0., 1.);
            (x - ax - t * vx).hypot(y - ay - t * vy)
        })
        .fold(f32::MAX, f32::min)
}
/// The tray icon for a glyph, drawn once at each size and kept.
pub fn icon(g: Glyph) -> TrayIcon {
    static ALL: OnceLock<Vec<Vec<Vec<u8>>>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let mut v = vec![Glyph::Idle, Glyph::Done, Glyph::Paused];
        v.extend((0..8).map(Glyph::Busy));
        v.into_iter()
            .map(|g| SIZES.iter().map(|&px| pixels(px, g)).collect())
            .collect()
    });
    let i = match g {
        Glyph::Idle => 0,
        Glyph::Done => 1,
        Glyph::Paused => 2,
        Glyph::Busy(n) => 3 + n as usize % 8,
    };
    let px = SIZES[0] as u32;
    let first = TrayIcon::rgba(px, px, all[i][0].clone());
    SIZES
        .iter()
        .zip(&all[i])
        .skip(1)
        .fold(first, |icon, (&px, p)| {
            icon.with_rgba(px as u32, px as u32, p.clone())
        })
        .template(true)
}
impl State {
    /// Keeps the menu-bar glyph in step with what WheelAI is doing; called on every tick.
    pub fn show_glyph(&mut self) {
        let shown = self.since.elapsed();
        let g = match self.stage {
            Stage::Busy => Glyph::Busy((shown.as_millis() / HOP % 8) as u8),
            Stage::Done if shown < CHECK => Glyph::Done,
            _ if self.paused => Glyph::Paused,
            _ => Glyph::Idle,
        };
        if g != self.glyph {
            self.glyph = g;
            if let Some(tray) = &self.tray {
                let _ = tray.set_icon(icon(g));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn alpha(p: &[u8], x: usize, y: usize) -> u8 {
        p[(y * PX + x) * 4 + 3]
    }
    #[test]
    fn idle_glyph_has_wedges_eyes_and_gaps() {
        let p = pixels(PX, Glyph::Idle);
        assert_eq!(p.len(), PX * PX * 4);
        // The top wedge, both eyes, the face between them and a gap between two wedges.
        assert!(alpha(&p, 22, 7) > 200);
        assert!(alpha(&p, 18, 21) > 200);
        assert!(alpha(&p, 25, 21) > 200);
        assert_eq!(alpha(&p, 22, 22), 0);
        let gap = (22. + 14.67 * 22.5f32.to_radians().sin()) as usize;
        let gy = (22. - 14.67 * 22.5f32.to_radians().cos()) as usize;
        assert_eq!(alpha(&p, gap, gy), 0);
        // Only alpha carries the shape, so the macOS menu bar can tint it as a template.
        assert!(p.chunks(4).all(|c| c[..3] == [26, 156, 130]));
    }
    #[test]
    fn working_lights_one_wedge_at_a_time() {
        let top = pixels(PX, Glyph::Busy(0));
        let right = pixels(PX, Glyph::Busy(2));
        // The top wedge is lit in the first and dimmed in the other.
        assert!(alpha(&top, 22, 7) > 200);
        assert!(alpha(&right, 22, 7) < 110);
        // The right-hand wedge, the other way round.
        assert!(alpha(&right, 36, 22) > 200);
        assert!(alpha(&top, 36, 22) < 110);
    }
    #[test]
    fn tray_sizes_keep_the_lit_wedge_apart() {
        for px in [16, 20, 24, 32] {
            // The middle of the top wedge, at grid point (12, 4).
            let at = (4 * px / 24) * px + px / 2;
            let lit = pixels(px, Glyph::Busy(0))[at * 4 + 3];
            let dim = pixels(px, Glyph::Busy(2))[at * 4 + 3];
            assert!(lit > 150 && dim < lit / 2 && dim > 0, "{px}: {lit} {dim}");
        }
    }
    #[test]
    fn done_shows_a_check_and_paused_closes_the_eyes() {
        let done = pixels(PX, Glyph::Done);
        // On the check's bend, where an eye would be empty.
        assert!(alpha(&done, 21, 26) > 150);
        let paused = pixels(PX, Glyph::Paused);
        // Closed eyes: inked across, empty above where an open eye would be.
        assert!(alpha(&paused, 18, 22) > 150);
        assert_eq!(alpha(&paused, 18, 19), 0);
    }
}

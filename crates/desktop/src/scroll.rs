//! Keep fractional rows across trackpad events, including native momentum.
use winit::event::MouseScrollDelta;

#[derive(Default, Clone, Copy)]
pub struct Scroll(f64);

impl Scroll {
    pub fn row(self) -> usize {
        (self.0 + 1e-8) as usize
    }

    pub fn offset(self, height: usize) -> usize {
        ((self.0 + 1e-8).fract() * height as f64) as usize
    }

    pub fn at(self, y: usize, height: usize) -> usize {
        self.row() + (y + self.offset(height)) / height
    }

    pub fn visible(
        self,
        area: std::ops::Range<usize>,
        height: usize,
        count: usize,
    ) -> impl Iterator<Item = (usize, usize, std::ops::Range<usize>)> {
        let start = area.start - self.offset(height);
        (self.row()..count)
            .zip((start..area.end).step_by(height))
            .map(move |(i, y)| (i, y, y.max(area.start)..(y + height).min(area.end)))
    }

    pub fn set(&mut self, row: usize) {
        self.0 = row as f64;
    }

    pub fn limit(&mut self, max: usize) {
        self.0 = self.0.min(max as f64);
    }

    pub fn reveal(&mut self, index: usize, rows: usize) {
        self.0 = self
            .0
            .clamp((index + 1).saturating_sub(rows) as f64, index as f64);
    }

    pub fn thumb(self, track: usize, max: usize) -> usize {
        (track as f64 * self.0.min(max as f64) / max.max(1) as f64) as usize
    }

    pub fn wheel(
        &mut self,
        delta: MouseScrollDelta,
        scale: f64,
        height: usize,
        lines: i32,
        max: usize,
    ) -> bool {
        let before = (self.row(), self.offset(height));
        let amount = match delta {
            MouseScrollDelta::PixelDelta(p) => p.y / scale / height as f64 * lines.signum() as f64,
            MouseScrollDelta::LineDelta(_, y) if y != 0. => y.signum() as f64 * lines as f64,
            _ => return false,
        };
        if !amount.is_finite() || amount == 0. {
            return false;
        }
        self.0 = (self.0 - amount).clamp(0., max as f64);
        before != (self.row(), self.offset(height))
    }
}

#[test]
fn trackpad_distance_clipping_and_hit_testing() {
    use winit::dpi::PhysicalPosition;
    let pixels = |y| MouseScrollDelta::PixelDelta(PhysicalPosition::new(9., y));
    for height in [11, 18, 23] {
        let mut scroll = Scroll::default();
        assert!(!scroll.wheel(pixels(0.), 2., height, 1, 20));
        assert!(!scroll.wheel(pixels(-1.), 2., height, 1, 20));
        assert!(scroll.wheel(pixels(-1.), 2., height, 1, 20));
        assert_eq!(scroll.offset(height), 1);
        for _ in 0..height {
            scroll.wheel(pixels(-2.), 2., height, 1, 20);
        }
        assert_eq!((scroll.row(), scroll.offset(height)), (1, 1));
        let area = 42..42 + height * 3;
        let mut count = 0;
        for (row, _, clip) in scroll.visible(area.clone(), height, 23) {
            for y in clip {
                assert_eq!(scroll.at(y - area.start, height), row);
                count += 1;
            }
        }
        assert_eq!(count, area.len());
        assert!(scroll.wheel(pixels(-5000.), 2., height, 1, 20));
        assert_eq!(scroll.row(), 20);
        assert!(!scroll.wheel(pixels(-10.), 2., height, 1, 20));
        assert!(scroll.wheel(pixels(-2.), 2., height, -1, 20));
        assert_eq!(scroll.offset(height), height - 1);
        scroll.reveal(0, 3);
        assert_eq!((scroll.row(), scroll.offset(height)), (0, 0));
        assert!(scroll.wheel(MouseScrollDelta::LineDelta(0., -1.), 2., height, 3, 20));
        assert_eq!(scroll.row(), 3);
    }
}

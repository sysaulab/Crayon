use std::rc::Rc;

use crate::config;

pub struct Brush {
    pub radius: i32,
    pub size: usize,
    /// Alpha used by accumulating strokes (a single stamp is deliberately faint).
    pub alpha: Vec<u8>,
}

impl Brush {
    pub fn generate(radius: i32) -> Self {
        let radius = radius.max(config::MIN_PEN_RADIUS);
        let size = (2 * radius + 1) as usize;
        let mut alpha = vec![0u8; size * size];

        let target = config::PEN_OPACITY.clamp(0.0, 1.0);
        let a_peak = 1.0 - (1.0 - target).powf(1.0 / (2.0 * radius as f64));

        let seed: u64 = config::BRUSH_SEED;

        let r_f = radius as f32;
        for y in 0..size {
            for x in 0..size {
                let dx = x as f32 - r_f;
                let dy = y as f32 - r_f;
                let d = (dx * dx + dy * dy).sqrt();

                let feather = config::BRUSH_FEATHER;
                let edge = if d < r_f - feather {
                    1.0
                } else if d > r_f {
                    0.0
                } else {
                    1.0 - (d - (r_f - feather)) / feather
                };

                let h = hash2(x as u32 + seed as u32, y as u32 + (seed >> 32) as u32);
                let grain = config::BRUSH_GRAIN_MIN
                    + config::BRUSH_GRAIN_RANGE * ((h & 0xffff) as f32 / 65535.0);

                let a = (a_peak as f32 * edge * grain * 255.0).clamp(0.0, 255.0) as u8;
                alpha[y * size + x] = a;
            }
        }

        // A lone stamp is faint so strokes can build up; the dot primitive
        // uses its own smooth, standard-opacity disc instead.
        Self {
            radius,
            size,
            alpha,
        }
    }
}

pub fn hash2(x: u32, y: u32) -> u32 {
    let mut h = x.wrapping_mul(0x9e3779b1) ^ y.wrapping_mul(0x85ebca77);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846ca68b);
    h ^= h >> 16;
    h
}

pub struct Pen {
    pub color: [u8; 3],
    pub radius: i32,
    pub brush: Rc<Brush>,
}

impl Pen {
    pub fn new() -> Self {
        let radius = config::DEFAULT_PEN_RADIUS;
        Self {
            color: [0, 0, 0],
            radius,
            brush: Rc::new(Brush::generate(radius)),
        }
    }
    pub fn set_radius(&mut self, r: i32) {
        let r = r.clamp(config::MIN_PEN_RADIUS, config::MAX_PEN_RADIUS);
        if r != self.radius {
            self.radius = r;
            self.brush = Rc::new(Brush::generate(r));
        }
    }
}

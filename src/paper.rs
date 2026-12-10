// paper.rs

use crate::config::{self, PaperProfile};

/// Which paper background to render.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum PaperStyle {
    /// Light, understated texture close to white (default).
    #[default]
    Subtle,
    /// The warm, visibly textured paper.
    Parchment,
    /// Plain white, no texture.
    None,
}

// Deterministic PRNG so the paper is stable across regenerations.
struct SplitMix64(u64);

impl PaperStyle {
    pub const ALL: [Self; 3] = [Self::Subtle, Self::Parchment, Self::None];

    /// Stable key used by the global preferences file (do not rename).
    pub fn preference_key(self) -> &'static str {
        match self {
            Self::Subtle => "subtle",
            Self::Parchment => "parchment",
            Self::None => "none",
        }
    }

    pub fn from_preference_key(key: &str) -> Option<Self> {
        match key {
            "subtle" => Some(Self::Subtle),
            "parchment" => Some(Self::Parchment),
            "none" => Some(Self::None),
            _ => None,
        }
    }

    #[allow(dead_code)] // English fallback and tests; Settings uses the locale catalog.
    /// Label shown in the Settings window. The default texture is presented as
    /// "Paper" while keeping its internal/CLI name `subtle`.
    pub fn ui_label(self) -> &'static str {
        match self {
            Self::Subtle => "Paper",
            Self::Parchment => "Parchment",
            Self::None => "Plain white",
        }
    }
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn hash2f(x: i32, y: i32, seed: u64) -> f32 {
    let h = (x as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ (y as u64).wrapping_mul(0x94d049bb133111eb)
        ^ seed;
    let mut z = h;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

fn value_noise(x: f32, y: f32, seed: u64) -> f32 {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash2f(x0, y0, seed);
    let b = hash2f(x0 + 1, y0, seed);
    let c = hash2f(x0, y0 + 1, seed);
    let d = hash2f(x0 + 1, y0 + 1, seed);
    let ab = a + (b - a) * sx;
    let cd = c + (d - c) * sx;
    ab + (cd - ab) * sy
}

// Soft, asymmetric roll-off for the paper brightness. The old hard clamp
// flattened clusters below 170 / above 255 into visible plateaus; tanh keeps
// the same tonal range while letting extreme values ease toward the bounds.
fn shade(profile: &PaperProfile, m: f32, f: f32) -> u8 {
    let d = m + f;
    let v = if d >= 0.0 {
        let range = profile.highlight_range.max(f32::EPSILON);
        profile.base_brightness + range * (d / range).tanh()
    } else {
        let range = profile.shadow_range.max(f32::EPSILON);
        profile.base_brightness - range * (-d / range).tanh()
    };
    (v * profile.brightness).clamp(0.0, 255.0) as u8
}

/// Generate a paper texture in the requested style.
pub fn generate_paper(style: PaperStyle, w: u32, h: u32) -> Vec<u8> {
    let pixels = (w as usize) * (h as usize);
    match style {
        PaperStyle::None => vec![255; pixels * 4],
        PaperStyle::Parchment => generate_textured(&config::PARCHMENT_PAPER, w, h, pixels),
        PaperStyle::Subtle => generate_textured(&config::SUBTLE_PAPER, w, h, pixels),
    }
}

fn generate_textured(profile: &PaperProfile, w: u32, h: u32, pixels: usize) -> Vec<u8> {
    let mut px = vec![0u8; pixels * 4];
    let seed: u64 = config::PAPER_SEED;

    // Signed fiber accumulation: >0 lightens, <0 darkens.
    let mut fiber = vec![0i16; pixels];

    let mut rng = SplitMix64::new(seed);
    let divisor = profile.fiber_density_divisor.max(1) as usize;
    let min_fibers = profile.min_fibers;
    let max_fibers = profile.max_fibers.max(min_fibers);
    let n_fibers = (pixels / divisor).clamp(min_fibers, max_fibers);

    for _ in 0..n_fibers {
        let x0 = rng.next_f32() * w as f32;
        let y0 = rng.next_f32() * h as f32;
        let angle = rng.next_f32() * std::f32::consts::TAU;
        let length = profile.fiber_min_length + rng.next_f32().powi(2) * profile.fiber_length_range;
        let strength = (rng.next_f32() - 0.5) * profile.fiber_strength;

        let dx = angle.cos();
        let dy = angle.sin();
        let steps = length.ceil() as i32;
        for s in 0..steps {
            let t = (s as f32 + 0.5) / steps as f32;
            let x = (x0 + dx * t * length).round() as i32;
            let y = (y0 + dy * t * length).round() as i32;
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                continue;
            }
            let taper = 1.0 - (t - 0.5).abs() * 2.0;
            let i = (y as usize) * (w as usize) + x as usize;
            let acc = fiber[i] as f32 + strength * taper;
            fiber[i] = acc.clamp(-profile.fiber_clamp, profile.fiber_clamp) as i16;
        }
    }

    for y in 0..h {
        for x in 0..w {
            let m: f32 = profile
                .noise_octaves
                .iter()
                .map(|&(scale, amplitude, seed_xor)| {
                    let scale = scale.max(f32::EPSILON);
                    (value_noise(x as f32 / scale, y as f32 / scale, seed ^ seed_xor) - 0.5)
                        * amplitude
                })
                .sum();

            let index = (y as usize) * (w as usize) + x as usize;
            let f = fiber[index] as f32;
            let v = shade(profile, m, f);
            let i = index * 4;
            // Slight warm tint: red a hair above green/blue.
            px[i] = v;
            px[i + 1] = (v as i32 - profile.tint_green).max(0) as u8;
            px[i + 2] = (v as i32 - profile.tint_blue).max(0) as u8;
            px[i + 3] = 255;
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    // Diagnostic: writes /tmp/paper_raw.png and /tmp/paper_sky.png.
    // Run with: cargo test dump_paper_preview -- --ignored
    #[test]
    #[ignore]
    fn dump_paper_preview() {
        use std::fs::File;
        use std::io::BufWriter;

        let (w, h) = (1600u32, 1200u32);
        let t0 = std::time::Instant::now();
        let px = generate_paper(PaperStyle::Parchment, w, h);
        eprintln!("generate_paper {w}x{h}: {:?}", t0.elapsed());

        let file = File::create("/tmp/paper_raw.png").unwrap();
        let mut enc = png::Encoder::new(BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(&px).unwrap();

        // Composite over a flat sky fill, the way the shader does.
        let sky = config::PAPER_PREVIEW_SKY;
        let mut comp = Vec::with_capacity(px.len());
        for p in px.chunks_exact(4) {
            comp.push((p[0] as u32 * sky[0] / 255) as u8);
            comp.push((p[1] as u32 * sky[1] / 255) as u8);
            comp.push((p[2] as u32 * sky[2] / 255) as u8);
            comp.push(255);
        }
        let file = File::create("/tmp/paper_sky.png").unwrap();
        let mut enc = png::Encoder::new(BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(&comp).unwrap();
    }

    #[test]
    fn shade_rolls_off_without_plateaus() {
        let p = &config::PARCHMENT_PAPER;
        assert_eq!(shade(p, 0.0, 0.0), 228);
        let a = shade(p, 0.0, -58.0);
        let b = shade(p, 0.0, -90.0);
        let c = shade(p, 0.0, -140.0);
        assert!(a < 228 && a > 175, "mid-dark should lift, got {a}");
        assert!(b < a && b > 170, "shade should keep falling, got {b}");
        assert!(
            c < b && c >= 170,
            "extreme dark should ease to 170, got {c}"
        );
        assert!(shade(p, 0.0, -10_000.0) >= 170);
        assert!(shade(p, 0.0, 10_000.0) >= 250);

        // Monotonic across the whole tonal range.
        let mut last = 0u8;
        let mut d = -400.0f32;
        while d <= 400.0 {
            let v = shade(p, 0.0, d);
            assert!(v >= last, "shade must not decrease (d={d})");
            last = v;
            d += 1.0;
        }
    }

    #[test]
    fn generated_paper_is_opaque_and_in_range() {
        let px = generate_paper(PaperStyle::Parchment, 48, 48);
        for p in px.chunks_exact(4) {
            assert_eq!(p[3], 255);
            assert!((170..=255).contains(&p[0]), "red {} out of range", p[0]);
            assert!(p[1] <= p[0] && p[2] <= p[0], "warm tint should lower G/B");
        }
    }

    #[test]
    fn plain_paper_is_white() {
        let px = generate_paper(PaperStyle::None, 8, 8);
        for p in px.chunks_exact(4) {
            assert_eq!(p, [255, 255, 255, 255]);
        }
    }

    #[test]
    fn default_paper_is_lighter_and_softer_than_parchment() {
        fn stats(px: &[u8]) -> (f64, f64) {
            let values: Vec<f64> = px.chunks_exact(4).map(|p| p[0] as f64).collect();
            let mean = values.iter().sum::<f64>() / values.len() as f64;
            let variance =
                values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64;
            (mean, variance.sqrt())
        }

        let subtle = generate_paper(PaperStyle::Subtle, 96, 96);
        let parchment = generate_paper(PaperStyle::Parchment, 96, 96);
        let (subtle_mean, subtle_std) = stats(&subtle);
        let (parchment_mean, parchment_std) = stats(&parchment);

        assert!(
            subtle_mean > parchment_mean,
            "default should be lighter ({subtle_mean} vs {parchment_mean})"
        );
        assert!(
            subtle_std < parchment_std,
            "default should be less textured ({subtle_std} vs {parchment_std})"
        );
        assert!(
            subtle_mean >= 235.0,
            "default paper should stay near white, got {subtle_mean}"
        );
    }

    #[test]
    fn default_style_is_subtle() {
        assert_eq!(PaperStyle::default(), PaperStyle::Subtle);
    }
}

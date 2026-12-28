//! From a cover to the background's 64x64 picture and accent colour: Aeri's src/art.rs
//! (GPL-3.0), without its UI types and with 16 bits a channel, so big screens don't band.

pub const SIZE: usize = 64;
const TINT: f32 = 0.45;
const TINT_LUMA: f32 = 110.0;
const VIVID_SCORE: f32 = 0.05;
const VIVID_SHARE: f32 = 0.015;
const HUE_BINS: usize = 12;
const ACCENT_LUMA: f32 = 90.0;
const GREYSCALE: f32 = 0.05;

/// What white and grey turn into where the cover has no colour of its own: lamplight.
/// Unlike Aeri, whose white is only behind a window: a whole white desktop glares.
const WARM: Px = [0.95, 0.56, 0.28];

/// RGB, 0..1, as shown (sRGB encoded).
pub type Px = [f32; 3];

#[derive(Clone)]
pub struct Art {
    pub px: Vec<Px>,
    pub accent: Px,
    /// What the picture is multiplied with, so a bright cover doesn't glare.
    pub dim: f32,
}

fn luma(p: Px) -> f32 {
    0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]
}

/// 1 for grey and white, 0 for anything with a colour to it.
fn colourless(p: Px) -> f32 {
    let (max, min) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
    1.0 - smoothstep(0.12, 0.4, (max - min) / max.max(1e-4))
}

/// How much of a cover's own light shows where it's drawn itself: a white one is toned down.
pub fn cover_light(small: &[Px]) -> f32 {
    let brightness = small.iter().map(|&p| luma(p)).sum::<f32>() / small.len().max(1) as f32;
    1.0 - 0.4 * smoothstep(0.45, 0.9, brightness)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// Aeri's dimming of a cover this bright in its own theme, with the listener's background
/// brightness: up to a fifth of full brightness it's left alone, above that it eases to 0.3.
fn dim(brightness: f32, user: f32) -> f32 {
    let base = (0.85 * user).min(1.0);
    let shown = brightness * base * 0.7;
    let (knee, room) = (0.2, 0.1);
    let readable = if shown <= knee { 1.0 } else { (knee + room * (1.0 - (-(shown - knee) / room).exp())) / shown };
    base * readable
}

/// `small`: the cover's square, SIZE x SIZE, 0..1.
pub fn process(small: &[Px], user_brightness: f32) -> Art {
    let n = small.len() as f32;
    let (accent, colour) = analyse(small);
    let brightness = small.iter().map(|&p| luma(p)).sum::<f32>() / n;
    // Dark parts are pulled toward the accent, dimmed to the cover's own level.
    let level = small.iter().map(|p| p[0].max(p[1]).max(p[2])).sum::<f32>() / n;
    let most = accent[0].max(accent[1]).max(accent[2]);
    let k = (TINT_LUMA / 255.0 / luma(accent).max(1.0 / 255.0)).min(level / most.max(1.0 / 255.0)).min(1.0);
    let mut px: Vec<Px> = small
        .iter()
        .map(|&p| {
            let pull = (1.0 - smoothstep(0.0, 0.5, luma(p))) * TINT * colour;
            std::array::from_fn(|c| to_linear(p[c] + (accent[c] * k - p[c]) * pull))
        })
        .collect();
    for _ in 0..3 {
        px = blur(&px, 6);
    }
    for v in px.iter_mut().flatten() {
        *v = to_srgb(*v);
    }
    let accent = {
        let k = colourless(accent);
        std::array::from_fn(|c| accent[c] + (WARM[c] - accent[c]) * k)
    };
    // Areas without colour take on the cover's, or lamplight, and lose their glare.
    let most = accent[0].max(accent[1]).max(accent[2]);
    for p in &mut px {
        let light = p[0].max(p[1]).max(p[2]);
        let k = colourless(*p) * 0.85;
        let level = light * (1.0 - 0.4 * light * k);
        *p = std::array::from_fn(|c| p[c] * level / light.max(1e-4) * (1.0 - k) + accent[c] / most * level * k);
    }
    // The accent as shown: washed toward white until it can be seen.
    let t = ((ACCENT_LUMA / 255.0 - luma(accent)) / (1.0 - luma(accent)).max(0.01)).clamp(0.0, 1.0);
    Art { px, accent: accent.map(|v| v + (1.0 - v) * t), dim: dim(brightness, user_brightness) }
}

/// What a song without a cover gets.
pub fn idle(user_brightness: f32) -> Art {
    let px = (0..SIZE * SIZE)
        .map(|i| {
            let (x, y) = ((i % SIZE) as f32 / SIZE as f32, (i / SIZE) as f32 / SIZE as f32);
            [40.0 + 70.0 * (1.0 - y) * x, 18.0 + 10.0 * y, 46.0 + 60.0 * y * (1.0 - x)].map(|v| v / 255.0)
        })
        .collect();
    Art { px, accent: [0.8, 0.6, 0.9], dim: dim(0.0, user_brightness) }
}

/// The picture on screen `k` of the way from `a` to `b`, for a song skipped mid-fade.
pub fn between(a: &Art, b: &Art, k: f32) -> Art {
    if k >= 1.0 {
        return b.clone();
    }
    let mix = |x: f32, y: f32| x + (y - x) * k;
    let dim = mix(a.dim, b.dim).max(0.001);
    let px = a.px.iter().zip(&b.px).map(|(p, q)| std::array::from_fn(|c| (mix(p[c] * a.dim, q[c] * b.dim) / dim).min(1.0))).collect();
    Art { px, accent: std::array::from_fn(|c| mix(a.accent[c], b.accent[c])), dim }
}

/// A box blur across and down, edges held.
fn blur(src: &[Px], r: isize) -> Vec<Px> {
    let n = SIZE as isize;
    let pass = |src: &[Px], at: &dyn Fn(isize, isize) -> usize| {
        let mut out = vec![[0.0; 3]; src.len()];
        for line in 0..n {
            for i in 0..n {
                let mut sum = [0.0; 3];
                for o in -r..=r {
                    let p = src[at(line, (i + o).clamp(0, n - 1))];
                    (0..3).for_each(|c| sum[c] += p[c]);
                }
                out[at(line, i)] = sum.map(|v| v / (2 * r + 1) as f32);
            }
        }
        out
    };
    let across = pass(src, &|y, x| (y * n + x) as usize);
    pass(&across, &|x, y| (y * n + x) as usize)
}

/// The accent and how colourful the cover is, 0..1. See Aeri's `analyse` for the reasons.
fn analyse(img: &[Px]) -> (Px, f32) {
    let n = img.len() as f32;
    let (mut sum, mut chroma, mut bins, mut vivid_n) = ([0.0f32; 3], 0.0f32, [[0.0f32; 5]; HUE_BINS], 0.0f32);
    for &rgb in img {
        (0..3).for_each(|c| sum[c] += rgb[c]);
        let (max, min) = (rgb[0].max(rgb[1]).max(rgb[2]), rgb[0].min(rgb[1]).min(rgb[2]));
        chroma += max - min;
        if max <= 0.45 {
            continue;
        }
        let sat = (max - min) / max;
        let score = sat * sat * (1.0 - (max - 0.75).abs()) * smoothstep(0.45, 0.6, max);
        if score > VIVID_SCORE {
            let bin = &mut bins[hue_bin(rgb, max, min)];
            (0..3).for_each(|c| bin[c] += rgb[c] * score);
            bin[3] += score;
            bin[4] += 1.0;
            vivid_n += 1.0;
        }
    }
    let mean = sum.map(|v| v / n);
    let colour = smoothstep(GREYSCALE, 0.26, (chroma / n + vivid_n / n * 0.35).clamp(0.0, 1.0));
    let neutral = if luma(mean) > 0.6 { 140.0 } else { 210.0 } / 255.0;
    let group = |i: usize| {
        let mut g = [0.0f32; 5];
        for d in [HUE_BINS - 1, 0, 1] {
            (0..5).for_each(|c| g[c] += bins[(i + d) % HUE_BINS][c]);
        }
        g
    };
    let vivid = (0..HUE_BINS).filter(|&i| bins[i][3] * 4.0 >= group(i)[3]).map(group).filter(|g| g[4] / n >= VIVID_SHARE).max_by(|a, b| a[3].total_cmp(&b[3]));
    let accent = if let Some(v) = vivid {
        lift([v[0] / v[3], v[1] / v[3], v[2] / v[3]], 3.5)
    } else {
        let keep = (colour * 2.0).min(1.0);
        lift(mean, 3.0).map(|v| neutral + (v - neutral) * keep)
    };
    (accent, colour)
}

fn hue_bin(rgb: Px, max: f32, min: f32) -> usize {
    let d = max - min;
    let h = if max == rgb[0] {
        ((rgb[1] - rgb[2]) / d).rem_euclid(6.0)
    } else if max == rgb[1] {
        (rgb[2] - rgb[0]) / d + 2.0
    } else {
        (rgb[0] - rgb[1]) / d + 4.0
    };
    ((h / 6.0 * HUE_BINS as f32) as usize).min(HUE_BINS - 1)
}

fn lift(c: Px, most: f32) -> Px {
    let k = (220.0 / 255.0 / c[0].max(c[1]).max(c[2]).max(1.0 / 255.0)).clamp(1.0, most);
    c.map(|v| (v * k).min(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(c: Px) -> Vec<Px> {
        vec![c; SIZE * SIZE]
    }

    #[test]
    fn a_grey_or_white_cover_turns_warm_and_a_red_one_stays_red() {
        for v in [0.3, 1.0] {
            let grey = process(&flat([v; 3]), 1.1);
            for p in [grey.accent, grey.px[9]] {
                assert!(p[0] > p[1] * 1.2 && p[1] > p[2] * 1.2, "{v}: {p:?}");
            }
            assert!(grey.px[9][0] <= v * 1.01);
        }
        assert!(process(&flat([0.8, 0.1, 0.1]), 1.1).px[9][0] > 0.75);
        let red = process(&flat([0.8, 0.1, 0.1]), 1.1);
        assert!(red.accent[0] > red.accent[1] + 0.3, "{:?}", red.accent);
    }

    #[test]
    fn a_white_cover_is_dimmed_more_than_a_dark_one() {
        let (white, dark) = (process(&flat([1.0; 3]), 1.1), process(&flat([0.1; 3]), 1.1));
        assert!((dark.dim - 0.935).abs() < 1e-3);
        assert!(white.dim < 0.5, "{}", white.dim);
    }

    #[test]
    fn between_two_covers_starts_and_ends_on_them() {
        let (a, b) = (process(&flat([1.0; 3]), 1.0), process(&flat([0.0, 0.0, 0.5]), 1.0));
        for (k, want) in [(0.0, &a), (1.0, &b)] {
            let m = between(&a, &b, k);
            assert!((m.px[9][2] * m.dim - want.px[9][2] * want.dim).abs() < 1e-3);
        }
    }
}

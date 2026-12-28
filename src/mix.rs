//! Where the covers and words are while Automix mixes one song into the next, in the
//! same three looks as Aeri with Automix (its src/ui/mix.rs, GPL-3.0): places are in covers' widths from where the cover
//! always is.

/// How long before the mix the next cover looks out, in seconds.
pub const AHEAD: f32 = 8.0;

const PEEK: f32 = 0.3;
const PEEK_SCALE: f32 = 0.865;
const PEEK_ALPHA: f32 = 0.95;
const SLIDE: f32 = 0.39;
const SLID_SCALE: f32 = 0.92;
const GROW: f32 = 0.36;
const GROW_OVER: f32 = 0.42;
const HALF: f32 = 0.56;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The next cover looks out from behind this one, and comes to the front.
    Stack,
    /// It's announced small over this one, and grows into its place.
    Grow,
    /// A line says what's next; the covers dissolve where they are.
    Line,
    /// Nothing ahead of it.
    Off,
}

impl Look {
    pub fn from_key(key: &str) -> Self {
        match key {
            "grow" => Self::Grow,
            "line" => Self::Line,
            "off" => Self::Off,
            _ => Self::Stack,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub right: f32,
    pub down: f32,
    pub scale: f32,
    pub alpha: f32,
}

/// Everything about a picture `p` of the way through the mix (0 to 1, half way as the basses
/// trade), what announces it `on` of the way up.
pub struct Places {
    pub next: Spot,
    pub old: Spot,
    /// The old and the new song's title and artist, and how far down both are.
    pub old_words: f32,
    pub next_words: f32,
    pub words_down: f32,
    /// What says the next song's name ahead of it.
    pub note: f32,
}

pub fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// `t` seconds into a mix `len` long whose basses trade at `swap`: how far through it is,
/// warped so the trade comes half way.
pub fn warped(t: f32, len: f32, swap: Option<f32>) -> f32 {
    let len = len.max(0.05);
    let turn = swap.map_or(0.5, |s| (s / len).clamp(0.1, 0.9));
    let x = (t / len).clamp(0.0, 1.0);
    if x < turn { 0.5 * x / turn } else { 0.5 + 0.5 * (x - turn) / (1.0 - turn) }
}

/// `over` and `under`: the room above the cover and below its text.
pub fn places(look: Look, over: f32, under: f32, on: f32, p: f32) -> Places {
    let on = smooth(0.0, 1.0, on);
    let (over, under) = (over.max(0.0), under.max(0.0));
    let turned = |from, turn, to| (1.0 - smooth(from, turn, p), smooth(turn, to, p));
    match look {
        Look::Stack => {
            let q = smooth(0.0, 1.0, p);
            let out = (0.5 + PEEK - PEEK_SCALE / 2.0) * on;
            let (old_words, next_words) = turned(0.42, 0.5, 0.58);
            Places {
                next: Spot { right: out * (1.0 - q), down: 0.0, scale: lerp(PEEK_SCALE, 1.0, q), alpha: on * lerp(PEEK_ALPHA, 1.0, q) },
                old: Spot { right: -SLIDE * q, down: 0.0, scale: lerp(1.0, SLID_SCALE, q), alpha: 1.0 - smooth(0.15, 0.9, p) },
                old_words,
                next_words,
                words_down: 0.0,
                note: 0.0,
            }
        }
        Look::Grow => {
            let small = GROW.min(under + 0.3);
            let over = over.min(GROW_OVER * small);
            let half = HALF.max(small);
            let turn = smooth(0.04, 0.42, p);
            let scale = lerp(lerp(small, half, turn), 1.0, smooth(0.6, 0.95, p));
            let top = -over * (1.0 - scale) / (1.0 - small);
            let made = under.min(small);
            let size = lerp(1.0 - (small - made), half, turn).min(1.0 + made - top - scale - over).max(0.0);
            let size = lerp(1.0, size, on);
            let less = (1.0 - size) / 2.0;
            let (old_words, next_words) = turned(0.52, 0.66, 0.8);
            Places {
                next: Spot { right: (scale - 1.0) / 2.0, down: top + (scale - 1.0) / 2.0, scale, alpha: on },
                old: Spot { right: -less, down: made * on + less, scale: size, alpha: 1.0 - smooth(0.54, 0.7, p) },
                old_words,
                next_words,
                words_down: made * on * (1.0 - smooth(0.6, 0.95, p)),
                note: on * (1.0 - smooth(0.64, 0.78, p)),
            }
        }
        Look::Line | Look::Off => {
            let still = Spot { right: 0.0, down: 0.0, scale: 1.0, alpha: 1.0 };
            let (old_words, next_words) = turned(0.42, 0.5, 0.58);
            Places {
                next: Spot { alpha: smooth(0.0, 0.75, p), ..still },
                old: Spot { alpha: 1.0 - smooth(0.5, 1.0, p), ..still },
                old_words,
                next_words,
                words_down: 0.0,
                note: if look == Look::Line { on * (1.0 - smooth(0.25, 0.6, p)) } else { 0.0 },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_starts_on_the_old_song_and_ends_on_the_new_one() {
        let still = Spot { right: 0.0, down: 0.0, scale: 1.0, alpha: 1.0 };
        for look in [Look::Stack, Look::Grow, Look::Line, Look::Off] {
            let a = places(look, 0.5, 0.3, 0.0, 0.0);
            assert_eq!((a.old, a.next.alpha, a.old_words, a.next_words, a.words_down, a.note), (still, 0.0, 1.0, 0.0, 0.0, 0.0), "{look:?}");
            let b = places(look, 0.5, 0.3, 1.0, 1.0);
            assert!((b.next.scale - 1.0).abs() + b.next.right.abs() + b.next.down.abs() + (b.next.alpha - 1.0).abs() < 1e-4, "{look:?} {:?}", b.next);
            assert_eq!((b.old.alpha, b.old_words, b.next_words, b.words_down, b.note), (0.0, 0.0, 1.0, 0.0, 0.0), "{look:?}");
        }
    }

    #[test]
    fn growing_the_next_cover_stays_clear_of_the_old_one_till_that_is_gone() {
        for i in 0..54 {
            let a = places(Look::Grow, 0.5, 0.3, 1.0, i as f32 / 100.0);
            let (next, old) = (a.next.down + a.next.scale / 2.0, a.old.down - a.old.scale / 2.0);
            assert!(next <= old + 1e-4, "{i}: {next} {old}");
        }
    }

    #[test]
    fn the_basses_trade_half_way() {
        assert_eq!((warped(-1.0, 12.0, Some(4.0)), warped(4.0, 12.0, Some(4.0)), warped(6.0, 12.0, None), warped(20.0, 12.0, None)), (0.0, 0.5, 0.5, 1.0));
    }
}

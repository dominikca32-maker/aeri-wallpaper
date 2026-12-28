//! The song's cover and its title and artist, as pictures for the shader.

use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::core::{HSTRING, w};

use crate::mix::Look;

/// Pixels along each side of the kept cover.
pub const COVER: usize = 512;

#[derive(Clone, Default)]
pub struct Card {
    /// COVER x COVER, RGBA; empty when the song has none.
    pub cover: Vec<u8>,
    /// How much of white shows, a byte for each pixel.
    pub text: Vec<u8>,
    pub size: (usize, usize),
}

/// The text's box for a cover shown `side` pixels wide.
pub fn text_size(side: f32) -> (usize, usize) {
    ((side * 1.7) as usize, (side * 0.17) as usize)
}

impl Card {
    /// The card on screen `k` of the way from `a` to `b`, for a song skipped mid-fade.
    pub fn between(a: &Card, b: &Card, k: f32) -> Card {
        let k = (k.clamp(0.0, 1.0) * 256.0) as u32;
        let mix = |a: &[u8], b: &[u8]| -> Vec<u8> {
            let at = |v: &[u8], i: usize| v.get(i).copied().unwrap_or(0) as u32;
            (0..a.len().max(b.len())).map(|i| ((at(a, i) * (256 - k) + at(b, i) * k) / 256) as u8).collect()
        };
        let text = if a.size == b.size { mix(&a.text, &b.text) } else { b.text.clone() };
        Card { cover: mix(&a.cover, &b.cover), text, size: b.size }
    }
}

/// Title over artist, centred, cut with "…" where they're too long. Drawn by GDI: its
/// library is loaded anyway, and it finds a font for any script.
pub fn text(title: &str, artist: &str, side: f32) -> (Vec<u8>, (usize, usize)) {
    let size = text_size(side);
    let split = size.1 * 56 / 100;
    write(size, DT_CENTER, &[(title, side * 0.064, 600, 245, 0, split), (artist, side * 0.047, 400, 180, split, size.1)])
}

/// The box of what says the next song's name, for a cover `side` wide.
pub fn note_size(look: Look, side: f32) -> (usize, usize) {
    if look == Look::Grow { ((side * 0.95) as usize, (side * 0.14) as usize) } else { ((side * 1.7) as usize, (side * 0.08) as usize) }
}

/// The next song's name: beside its small cover, or as a line of its own.
pub fn note(look: Look, title: &str, artist: &str, side: f32) -> (Vec<u8>, (usize, usize)) {
    let size = note_size(look, side);
    let split = size.1 * 56 / 100;
    // SAFETY: a text from this program.
    let next = unsafe { crate::t(w!("Next"), w!("Gleich")).to_string() }.unwrap_or_default();
    match look {
        Look::Grow => write(size, DT_LEFT, &[(title, side * 0.05, 600, 235, 0, split), (artist, side * 0.04, 400, 175, split, size.1)]),
        Look::Line => write(size, DT_CENTER, &[(&format!("{next}: {title}"), side * 0.05, 400, 200, 0, size.1)]),
        _ => (Vec::new(), (0, 0)),
    }
}

/// Lines of text: what, how high, how bold, how light, from and to where down.
fn write((w, h): (usize, usize), place: DRAW_TEXT_FORMAT, lines: &[(&str, f32, i32, u32, usize, usize)]) -> (Vec<u8>, (usize, usize)) {
    let mut out = vec![0; w * h];
    // SAFETY: the bitmap is w x h with 4 bytes a pixel and read before it's deleted; whatever
    // is made here is deleted here.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        if let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            let old = SelectObject(dc, bitmap.into());
            SetBkMode(dc, TRANSPARENT);
            for &(line, px, weight, grey, top, bottom) in lines {
                let font = CreateFontW(-(px as i32), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI"));
                let before = SelectObject(dc, font.into());
                SetTextColor(dc, COLORREF(grey * 0x010101));
                let mut line = HSTRING::from(line).to_vec();
                if !line.is_empty() {
                    DrawTextW(dc, &mut line, &mut RECT { left: 0, top: top as i32, right: w as i32, bottom: bottom as i32 }, place | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
                }
                SelectObject(dc, before);
                let _ = DeleteObject(font.into());
            }
            let _ = GdiFlush();
            for (o, p) in out.iter_mut().zip(std::slice::from_raw_parts(bits as *const [u8; 4], w * h)) {
                *o = p[1];
            }
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap.into());
        }
        let _ = DeleteDC(dc);
    }
    (out, (w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_and_foreign_titles_are_drawn_inside_the_box() {
        for title in ["Short", "A very long title that will never fit into one line & ends all the same (Extended Remix)", "夜に駆ける"] {
            let (px, (w, h)) = text(title, "Who", 432.0);
            assert_eq!(px.len(), w * h);
            assert!(px[..w * h / 2].iter().any(|&v| v > 200), "{title}");
        }
        assert!(text("", "", 432.0).0.iter().all(|&v| v == 0));
    }

    #[test]
    fn a_cover_fades_out_to_a_song_without_one() {
        let a = Card { cover: vec![200; 8], text: vec![100; 2], size: (2, 1) };
        let b = Card { cover: vec![], text: vec![0; 2], size: (2, 1) };
        let m = Card::between(&a, &b, 0.5);
        assert_eq!((m.cover, m.text), (vec![100; 8], vec![50; 2]));
    }
}

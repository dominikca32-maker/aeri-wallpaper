//! The song's cover and its title and artist, as pictures for the shader.

use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::core::{HSTRING, w};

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
    let (w, h) = text_size(side);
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
            let split = h as i32 * 56 / 100;
            for (line, px, weight, grey, top, bottom) in [(title, side * 0.064, 600, 245u32, 0, split), (artist, side * 0.047, 400, 180, split, h as i32)] {
                let font = CreateFontW(-(px as i32), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI"));
                let before = SelectObject(dc, font.into());
                SetTextColor(dc, COLORREF(grey * 0x010101));
                let mut line = HSTRING::from(line).to_vec();
                if !line.is_empty() {
                    DrawTextW(dc, &mut line, &mut RECT { left: 0, top, right: w as i32, bottom }, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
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

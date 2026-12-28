//! What Aeri is playing, from its "Stream Deck" WebSocket on this PC, and the cover for it.
//! Runs on a thread of its own that sleeps in `read` between messages.

use std::io::{BufReader, Error, Read, Result, Write};
use std::net::TcpStream;
use std::sync::Mutex;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{HSTRING, PCWSTR, w};

use crate::art::{Px, SIZE};
use crate::card::COVER;

/// Aeri's own port; `AERI_PORT` is for test/covers.py, which plays Aeri's part.
pub fn port() -> u16 {
    std::env::var("AERI_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(26540)
}

#[derive(Default)]
pub struct Now {
    /// A song is there, playing or paused.
    pub song: bool,
    pub playing: bool,
    /// A new song, until the window takes it.
    pub new: Option<Song>,
}

pub struct Song {
    /// `None`: it has none.
    pub cover: Option<Cover>,
    pub title: String,
    pub artist: String,
}

pub struct Cover {
    /// 64x64, for the colours.
    pub small: Vec<Px>,
    /// `COVER` x `COVER`, RGBA, to show.
    pub big: Vec<u8>,
}

pub static NOW: Mutex<Now> = Mutex::new(Now { song: false, playing: false, new: None });

#[derive(serde::Deserialize)]
struct Snapshot {
    id: Option<String>,
    cover_url: Option<String>,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: String,
    playing: bool,
}

/// `msg` is posted to `hwnd` whenever `NOW` changes.
pub fn start(hwnd: HWND, msg: u32) {
    let hwnd = hwnd.0 as usize;
    let tell = move || {
        // SAFETY: posting to a window that may be gone only fails.
        let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(0), LPARAM(0)) };
    };
    let run = move || {
        // SAFETY: this thread's own COM apartment, for the picture decoder.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut shown: Option<(String, Option<String>, String, String)> = None;
        loop {
            let ended = listen(&mut |s| {
                let song = s.id.map(|id| (id, s.cover_url, s.title, s.artist));
                let mut changed = false;
                if let Some((_, url, title, artist)) = song.as_ref().filter(|_| song != shown) {
                    let cover = url.as_deref().and_then(|url| match cover(url) {
                        Ok(px) => Some(px),
                        Err(e) => {
                            crate::log(&format!("cover: {e}"));
                            None
                        }
                    });
                    NOW.lock().unwrap().new = Some(Song { cover, title: title.clone(), artist: artist.clone() });
                    shown = song.clone();
                    changed = true;
                }
                let mut now = NOW.lock().unwrap();
                changed |= now.song != song.is_some() || now.playing != s.playing;
                (now.song, now.playing) = (song.is_some(), s.playing);
                drop(now);
                if changed {
                    tell();
                }
            });
            let was = {
                let mut now = NOW.lock().unwrap();
                now.playing = false;
                std::mem::take(&mut now.song)
            };
            if was {
                crate::log(&format!("aeri: {ended:?}"));
                tell();
            }
            std::thread::sleep(Duration::from_secs(3));
        }
    };
    std::thread::Builder::new().name("aeri".into()).stack_size(256 << 10).spawn(run).expect("a thread");
}

fn bad(what: &str) -> Error {
    Error::other(what.to_owned())
}

/// Connects and hands every message to `each` until the connection ends.
fn listen(each: &mut dyn FnMut(Snapshot)) -> Result<()> {
    let port = port();
    let mut out = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(2))?;
    out.write_all(format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: YWVyaS1oaW50ZXJncnVuZA==\r\nSec-WebSocket-Version: 13\r\n\r\n").as_bytes())?;
    let mut input = BufReader::new(out.try_clone()?);
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut b = [0];
        input.read_exact(&mut b)?;
        head.push(b[0]);
        if head.len() > 8192 {
            return Err(bad("handshake too long"));
        }
    }
    if !head.starts_with(b"HTTP/1.1 101") {
        return Err(bad("not a WebSocket"));
    }
    let mut message = Vec::new();
    loop {
        let (last, kind, data) = frame(&mut input)?;
        match kind {
            0 | 1 => {
                message.extend_from_slice(&data);
                if message.len() > 4 << 20 {
                    return Err(bad("message too long"));
                }
                if last {
                    match serde_json::from_slice(&message) {
                        Ok(s) => each(s),
                        Err(e) => crate::log(&format!("aeri: {e}")),
                    }
                    message.clear();
                }
            }
            8 => return Ok(()),
            // A ping: the same back, "masked" with zeroes as a client has to.
            9 if data.len() < 126 => {
                let mut pong = vec![0x8A, 0x80 | data.len() as u8, 0, 0, 0, 0];
                pong.extend_from_slice(&data);
                out.write_all(&pong)?;
            }
            _ => {}
        }
    }
}

/// One frame from the server: whether it's its message's last, its kind and its data.
fn frame(input: &mut impl Read) -> Result<(bool, u8, Vec<u8>)> {
    let mut h = [0u8; 2];
    input.read_exact(&mut h)?;
    let len = match h[1] {
        126 => {
            let mut l = [0; 2];
            input.read_exact(&mut l)?;
            u16::from_be_bytes(l) as u64
        }
        127 => {
            let mut l = [0; 8];
            input.read_exact(&mut l)?;
            u64::from_be_bytes(l)
        }
        n if n < 126 => n as u64,
        _ => return Err(bad("a masked frame")),
    };
    if len > 4 << 20 {
        return Err(bad("frame too long"));
    }
    let mut data = vec![0; len as usize];
    input.read_exact(&mut data)?;
    Ok((h[0] & 0x80 != 0, h[0] & 0x0F, data))
}

/// Google's covers come in any size: one about as big as it's shown.
fn sized_url(url: &str) -> String {
    match url.rsplit_once("=w") {
        Some((base, size)) if url.contains("googleusercontent.com/") || url.contains("ggpht.com/") => {
            let rest = size.splitn(3, '-').nth(2).map(|r| format!("-{r}")).unwrap_or_default();
            format!("{base}=w544-h544{rest}")
        }
        _ => url.to_owned(),
    }
}

fn cover(url: &str) -> windows::core::Result<Cover> {
    if let Some(path) = url.strip_prefix("file:///") {
        return decode(&std::fs::read(path)?);
    }
    decode(&fetch(&sized_url(url))?)
}

struct Handle(*mut std::ffi::c_void);
impl Handle {
    fn new(h: *mut std::ffi::c_void) -> windows::core::Result<Self> {
        if h.is_null() { Err(windows::core::Error::from_thread()) } else { Ok(Self(h)) }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: a handle WinHTTP gave out, closed once.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn fetch(url: &str) -> windows::core::Result<Vec<u8>> {
    let url = HSTRING::from(url);
    let mut parts = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, dwExtraInfoLength: u32::MAX, ..Default::default() };
    // SAFETY: the strings outlive the calls, and `parts` points into `url`; buffers are passed with their sizes.
    unsafe {
        WinHttpCrackUrl(&url, 0, &mut parts)?;
        let host = HSTRING::from_wide(std::slice::from_raw_parts(parts.lpszHostName.0, parts.dwHostNameLength as usize));
        let session = Handle::new(WinHttpOpen(w!("Mozilla/5.0"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 8000)?;
        let connection = Handle::new(WinHttpConnect(session.0, &host, parts.nPort, 0))?;
        let flags = if parts.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let request = Handle::new(WinHttpOpenRequest(connection.0, w!("GET"), PCWSTR(parts.lpszUrlPath.0), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        let mut body = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let mut n = 0;
            WinHttpReadData(request.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut n)?;
            if n == 0 || body.len() > 8 << 20 {
                return Ok(body);
            }
            body.extend_from_slice(&buf[..n as usize]);
        }
    }
}

/// The picture's middle square, small and big. A video's 4:3 thumbnail has black bars above and
/// below, which go too (Aeri's `square_crop_px`).
fn decode(bytes: &[u8]) -> windows::core::Result<Cover> {
    // SAFETY: plain COM calls; `bytes` outlives the stream, and the buffer has the size passed.
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let picture = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        picture.GetSize(&mut w, &mut h)?;
        let ratio = w as f32 / h.max(1) as f32;
        let side = if ratio > 1.6 { h } else if ratio > 1.2 { h * 3 / 4 } else { w.min(h) }.max(1);
        let clip = factory.CreateBitmapClipper()?;
        clip.Initialize(&picture, &WICRect { X: ((w - side) / 2) as i32, Y: ((h - side) / 2) as i32, Width: side as i32, Height: side as i32 })?;
        let rgb = factory.CreateFormatConverter()?;
        rgb.Initialize(&clip, &GUID_WICPixelFormat24bppRGB, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        // Decoded once, for both sizes.
        let whole = factory.CreateBitmapFromSource(&rgb, WICBitmapCacheOnLoad)?;
        let scaled = |n: usize| -> windows::core::Result<Vec<u8>> {
            let to = factory.CreateBitmapScaler()?;
            to.Initialize(&whole, n as u32, n as u32, WICBitmapInterpolationModeFant)?;
            let mut out = vec![0u8; n * n * 3];
            to.CopyPixels(std::ptr::null(), n as u32 * 3, &mut out)?;
            Ok(out)
        };
        Ok(Cover {
            small: scaled(SIZE)?.chunks_exact(3).map(|p| [p[0], p[1], p[2]].map(|v| v as f32 / 255.0)).collect(),
            big: scaled(COVER)?.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_are_asked_for_in_the_size_shown() {
        assert_eq!(sized_url("https://yt3.googleusercontent.com/ab=w120-h120-l90-rj"), "https://yt3.googleusercontent.com/ab=w544-h544-l90-rj");
        assert_eq!(sized_url("https://lh3.googleusercontent.com/ab=w60-h60"), "https://lh3.googleusercontent.com/ab=w544-h544");
        assert_eq!(sized_url("https://i.ytimg.com/vi/x/hqdefault.jpg?a=w1"), "https://i.ytimg.com/vi/x/hqdefault.jpg?a=w1");
    }

    #[test]
    fn frames_of_every_length_are_read() {
        let long = vec![b'x'; 300];
        let mut bytes = vec![0x81, 2, b'h', b'i', 0x01, 126, 1, 44];
        bytes.extend(&long);
        let mut input = &bytes[..];
        assert_eq!(frame(&mut input).unwrap(), (true, 1, b"hi".to_vec()));
        assert_eq!(frame(&mut input).unwrap(), (false, 1, long));
        assert!(frame(&mut input).is_err());
    }
}

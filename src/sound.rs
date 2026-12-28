//! What Aeri plays on this PC, and only that (Windows' per-process loopback): the 24 bars and
//! the loudness, measured as Aeri does (its src/audio/spectrum.rs and `level`, GPL-3.0).
//! While Aeri sends its own measurements (`aeri::BARS`), those are shown and nothing is recorded.
//! Drained from the drawing loop, so there's no thread for it.

use std::f32::consts::PI;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::*;
use windows::Win32::NetworkManagement::IpHelper::{GetTcpTable2, MIB_TCP_STATE_LISTEN, MIB_TCPROW2, MIB_TCPTABLE2};
use windows::Win32::System::Com::BLOB;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{Interface, Ref, Result, implement};

pub const BARS: usize = 24;
const RATE: f32 = 48_000.0;
const WINDOW: u32 = 1024;
const FLOOR_DB: f32 = 60.0;
/// The loudness songs are brought to before Aeri's volume, which the captured sound has on it.
const USUAL_RMS: f32 = 0.2;

#[derive(Clone, Copy, Default)]
struct BandPass {
    b0: f32,
    a1: f32,
    a2: f32,
    x: [f32; 2],
    y: [f32; 2],
}

impl BandPass {
    fn new(hz: f32, q: f32) -> Self {
        let w = 2.0 * PI * hz / RATE;
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self { b0: alpha / a0, a1: -2.0 * w.cos() / a0, a2: (1.0 - alpha) / a0, ..Default::default() }
    }

    fn run(&mut self, x: f32) -> f32 {
        let mut y = self.b0 * (x - self.x[1]) - self.a1 * self.y[0] - self.a2 * self.y[1];
        if y.abs() < 1e-20 {
            y = 0.0;
        }
        (self.x, self.y) = ([x, self.x[0]], [y, self.y[0]]);
        y
    }
}

pub struct Meter {
    bands: [BandPass; BARS],
    power: [f32; BARS],
    total: f32,
    frames: u32,
    /// The loudest it has been lately: what undoes the volume.
    peak: f32,
    pub bars: [f32; BARS],
    pub level: f32,
    pub heard: Option<Instant>,
}

impl Meter {
    pub fn new() -> Self {
        let step = (16_000.0f32 / 40.0).powf(1.0 / (BARS - 1) as f32);
        let q = step.sqrt() / (step - 1.0);
        Self { bands: std::array::from_fn(|i| BandPass::new(40.0 * step.powi(i as i32), q)), power: [0.0; BARS], total: 0.0, frames: 0, peak: 0.0, bars: [0.0; BARS], level: 0.0, heard: None }
    }

    fn push(&mut self, l: f32, r: f32) {
        let x = (l + r) / 2.0;
        for (band, p) in self.bands.iter_mut().zip(&mut self.power) {
            let y = band.run(x);
            *p += y * y;
        }
        self.total += (l * l + r * r) / 2.0;
        self.frames += 1;
        if self.frames == WINDOW {
            self.measure();
        }
    }

    /// Takes what Aeri measured, smoothed already.
    fn take(&mut self, sent: &[u8; 25]) {
        for (shown, v) in self.bars.iter_mut().zip(sent) {
            *shown += (*v as f32 / 255.0 - *shown) * 0.7;
        }
        // Brought to the usual loudness as in `measure`.
        let rms = sent[24] as f32 / 255.0;
        self.peak = if rms > self.peak { self.peak + (rms - self.peak) * 0.3 } else { self.peak * 0.999 };
        self.level = if rms > 0.0 { (rms * (USUAL_RMS * 1.4 / self.peak.max(1e-3)).clamp(0.5, 300.0)).min(1.0) } else { 0.0 };
        if sent.iter().any(|&v| v > 0) {
            self.heard = Some(Instant::now());
        }
    }

    fn measure(&mut self) {
        let rms = (self.total / WINDOW as f32).sqrt();
        // Halves in about 14 s.
        self.peak = if rms > self.peak { self.peak + (rms - self.peak) * 0.3 } else { self.peak * 0.999 };
        let silent = rms < 1e-5;
        if !silent {
            self.heard = Some(Instant::now());
        }
        let gain = if silent { 0.0 } else { (USUAL_RMS * 1.4 / self.peak.max(1e-5)).clamp(0.5, 300.0) };
        for (p, shown) in self.power.iter_mut().zip(&mut self.bars) {
            let db = 10.0 * (*p / WINDOW as f32 * 2.0 * gain * gain).max(1e-12).log10();
            let v = ((db + FLOOR_DB) / FLOOR_DB).clamp(0.0, 1.0);
            *shown += (v - *shown) * if v > *shown { 0.6 } else { 0.15 };
            *p = 0.0;
        }
        let loud = rms * gain;
        self.level += (loud.min(1.0) - self.level) * if loud > self.level { 0.6 } else { 0.08 };
        (self.total, self.frames) = (0.0, 0);
    }

    /// Whether there's been sound in the last moments.
    pub fn sounding(&self) -> bool {
        self.heard.is_some_and(|t| t.elapsed() < Duration::from_millis(1500))
    }
}

/// The program that listens on `port` on this PC.
fn owner(port: u16) -> Option<u32> {
    let mut size = 0;
    // SAFETY: the first call asks for the size; the second gets a buffer that big, aligned for the table's u32s.
    unsafe {
        GetTcpTable2(None, &mut size, false);
        let mut buf = vec![0u32; size as usize / 4 + 256];
        size = buf.len() as u32 * 4;
        if GetTcpTable2(Some(buf.as_mut_ptr() as *mut MIB_TCPTABLE2), &mut size, false) != 0 {
            return None;
        }
        let rows = std::slice::from_raw_parts(buf.as_ptr().add(1) as *const MIB_TCPROW2, buf[0] as usize);
        rows.iter().find(|r| r.dwState == MIB_TCP_STATE_LISTEN.0 as u32 && u16::from_be(r.dwLocalPort as u16) == port).map(|r| r.dwOwningPid)
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Ready(Sender<Result<IAudioClient>>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Ready_Impl {
    fn ActivateCompleted(&self, op: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let client = || -> Result<IAudioClient> {
            let (mut hr, mut client) = (Default::default(), None);
            // SAFETY: both are out-parameters.
            unsafe { op.ok()?.GetActivateResult(&mut hr, &mut client)? };
            hr.ok()?;
            client.ok_or_else(windows::core::Error::empty)?.cast()
        };
        let _ = self.0.send(client());
        Ok(())
    }
}

enum State {
    Off,
    Waiting(Receiver<Result<IAudioClient>>),
    On(IAudioClient, IAudioCaptureClient),
    Failed(Instant),
}

pub struct Sound {
    state: State,
    pub meter: Meter,
    /// When the last of Aeri's own bars came that are shown.
    taken: Option<Instant>,
}

impl Sound {
    pub fn new() -> Self {
        Self { state: State::Off, meter: Meter::new(), taken: None }
    }

    pub fn stop(&mut self) {
        if let State::On(client, _) = &self.state {
            // SAFETY: a client this made.
            let _ = unsafe { client.Stop() };
        }
        self.state = State::Off;
        self.meter = Meter::new();
    }

    /// Starts listening if it isn't, and measures what has come in since the last call.
    pub fn poll(&mut self) {
        let sent = crate::aeri::BARS.lock().unwrap().filter(|(_, at)| at.elapsed() < Duration::from_millis(1500));
        if let Some((sent, at)) = sent {
            if !matches!(self.state, State::Off) {
                self.stop();
            }
            if self.taken != Some(at) {
                self.taken = Some(at);
                self.meter.take(&sent);
            }
            return;
        }
        let next = match &self.state {
            State::Off => Some(Self::ask()),
            State::Failed(at) if at.elapsed() > Duration::from_secs(10) => Some(Self::ask()),
            State::Failed(_) => None,
            State::Waiting(rx) => match rx.try_recv() {
                Ok(client) => Some(client.and_then(Self::listen)),
                Err(_) => None,
            },
            State::On(_, capture) => match drain(capture, &mut self.meter) {
                Ok(()) => None,
                Err(e) => Some(Err(e)),
            },
        };
        if let Some(next) = next {
            self.state = next.unwrap_or_else(|e| {
                crate::log(&format!("sound: {e}"));
                State::Failed(Instant::now())
            });
        }
    }

    fn ask() -> Result<State> {
        let pid = owner(crate::aeri::port()).ok_or_else(windows::core::Error::empty)?;
        let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 { ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: pid, ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE } },
        };
        let blob = BLOB { cbSize: size_of_val(&params) as u32, pBlobData: &mut params as *mut _ as *mut u8 };
        // Not dropped: it points at `params`, which Windows must not free.
        let prop = std::mem::ManuallyDrop::new(PROPVARIANT {
            Anonymous: PROPVARIANT_0 { Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 { vt: VT_BLOB, wReserved1: 0, wReserved2: 0, wReserved3: 0, Anonymous: PROPVARIANT_0_0_0 { blob } }) },
        });
        let (tx, rx) = channel();
        let ready: IActivateAudioInterfaceCompletionHandler = Ready(tx).into();
        // SAFETY: the parameters are copied during the call.
        unsafe { ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*prop), &ready)? };
        Ok(State::Waiting(rx))
    }

    fn listen(client: IAudioClient) -> Result<State> {
        let format = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: RATE as u32, nAvgBytesPerSec: RATE as u32 * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
        // SAFETY: the format (32-bit float, stereo) outlives the call.
        unsafe {
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, &format, None)?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(State::On(client, capture))
        }
    }
}

fn drain(capture: &IAudioCaptureClient, meter: &mut Meter) -> Result<()> {
    // SAFETY: the buffer holds `n` stereo float frames until it's released.
    unsafe {
        while capture.GetNextPacketSize()? > 0 {
            let (mut data, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
            capture.GetBuffer(&mut data, &mut n, &mut flags, None, None)?;
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                (0..n).for_each(|_| meter.push(0.0, 0.0));
            } else {
                std::slice::from_raw_parts(data as *const [f32; 2], n as usize).iter().for_each(|s| meter.push(s[0], s[1]));
            }
            capture.ReleaseBuffer(n)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(hz: f32, loud: f32) -> Meter {
        let mut m = Meter::new();
        for n in 0..96_000 {
            let x = (2.0 * PI * hz * n as f32 / RATE).sin() * loud;
            m.push(x, x);
        }
        m
    }

    #[test]
    fn a_tone_lights_its_own_bar_at_any_volume() {
        for (hz, bar) in [(40.0, 0), (1000.0, 12), (16_000.0, 23)] {
            for loud in [0.3, 0.01] {
                let m = after(hz, loud);
                let top = (0..BARS).max_by(|&a, &b| m.bars[a].total_cmp(&m.bars[b])).unwrap();
                assert!(top.abs_diff(bar) <= 1, "{hz} Hz lit bar {top}");
                assert!(m.bars[top] > 0.75, "{}", m.bars[top]);
            }
        }
    }

    #[test]
    fn silence_is_empty_and_not_heard() {
        let m = after(100.0, 0.0);
        assert!(m.bars.iter().all(|&v| v == 0.0) && m.level == 0.0 && !m.sounding());
    }
}

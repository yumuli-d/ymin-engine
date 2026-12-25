//! Shared system-output spectrum analysis for the sound-wave widget.
//!
//! One worker thread owns a WASAPI loopback stream on the default render
//! endpoint. Captured mono PCM feeds a real FFT (Hann window, logarithmically
//! spaced bands with dB mapping and band compensation). Every visible wave
//! widget (and the manager preview) reads the same published spectrum; no
//! instance starts its own capture thread.
use super::*;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const FFT_SIZE: usize = 2048;
pub(super) const BANDS: usize = 48;
/// Frequency edges used by the analyser (clamped to Nyquist when needed).
pub(super) const MIN_FREQ: f32 = 40.0;
pub(super) const MAX_FREQ: f32 = 16000.0;
const NOISE_FLOOR: f32 = 0.0012;
/// Global dB range represented by a raw snapshot value (before visual expansion).
pub(super) const DB_FLOOR: f32 = -58.0;
pub(super) const DB_CEIL: f32 = -8.0;

struct Analysis {
    bands: Vec<f32>,
}
static ANALYSIS: Mutex<Analysis> = Mutex::new(Analysis { bands: Vec::new() });
static SILENT: AtomicBool = AtomicBool::new(true);
static THREAD: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);
static STOP: AtomicBool = AtomicBool::new(false);

/// Latest log-frequency band values (0..1), always exactly `BANDS` entries.
pub(super) fn snapshot() -> Vec<f32> {
    let analysis = ANALYSIS.lock().unwrap_or_else(|e| e.into_inner());
    if analysis.bands.len() == BANDS {
        analysis.bands.clone()
    } else {
        vec![0.0; BANDS]
    }
}
pub(super) fn is_silent() -> bool {
    SILENT.load(Ordering::Relaxed)
}
/// Centre frequency (Hz) of a display band, used for band-preset weighting.
pub(super) fn band_center(index: usize) -> f32 {
    let ratio = MAX_FREQ / MIN_FREQ;
    MIN_FREQ * ratio.powf((index as f32 + 0.5) / BANDS as f32)
}

pub(super) fn ensure() {
    let mut thread = THREAD.lock().unwrap_or_else(|e| e.into_inner());
    if thread.is_none() {
        STOP.store(false, Ordering::SeqCst);
        if let Ok(handle) = std::thread::Builder::new()
            .name("ymin-wave".into())
            .spawn(capture_loop)
        {
            *thread = Some(handle);
        }
    }
}

pub(super) fn stop() {
    STOP.store(true, Ordering::SeqCst);
    let handle = THREAD.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(handle) = handle {
        let _ = handle.join();
    }
    ANALYSIS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .bands
        .clear();
    SILENT.store(true, Ordering::Relaxed);
}

fn capture_loop() {
    unsafe {
        let _ = CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        while !STOP.load(Ordering::Relaxed) {
            if capture_stream().is_err() {
                std::thread::sleep(Duration::from_millis(350));
            }
        }
        CoUninitialize();
    }
}

/// Iterative radix-2 Cooley-Tukey FFT, in place.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    if n <= 1 {
        return;
    }
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2usize;
    while len <= n {
        let angle = -std::f32::consts::TAU / len as f32;
        let (wlen_re, wlen_im) = (angle.cos(), angle.sin());
        let half = len / 2;
        let mut block = 0usize;
        while block < n {
            let (mut wr, mut wi) = (1.0f32, 0.0f32);
            for k in 0..half {
                let a = block + k;
                let b = a + half;
                let tr = re[b] * wr - im[b] * wi;
                let ti = re[b] * wi + im[b] * wr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let nr = wr * wlen_re - wi * wlen_im;
                wi = wr * wlen_im + wi * wlen_re;
                wr = nr;
            }
            block += len;
        }
        len <<= 1;
    }
}

/// Band bin ranges and per-band compensation gain (computed once per stream).
fn band_plan(sample_rate: u32) -> (Vec<(usize, usize, f32)>, f32) {
    let sr = sample_rate.max(8000) as f32;
    let max = MAX_FREQ.min(sr * 0.49);
    let min = MIN_FREQ;
    let ratio = (max / min).max(1.0);
    let bin_hz = sr / FFT_SIZE as f32;
    let mut plan = Vec::with_capacity(BANDS);
    for i in 0..BANDS {
        let lo = min * ratio.powf(i as f32 / BANDS as f32);
        let hi = min * ratio.powf((i + 1) as f32 / BANDS as f32);
        let a = ((lo / bin_hz).floor() as usize).clamp(1, FFT_SIZE / 2 - 2);
        let b = ((hi / bin_hz).ceil() as usize).clamp(a + 1, FFT_SIZE / 2);
        let center = (lo * hi).sqrt().max(1.0);
        // Gentle pink-ish tilt: lift the usually weaker upper bands.
        let tilt = (3.2 * (center / 1000.0).log2()).clamp(-10.0, 13.0);
        let gain = 10f32.powf(tilt / 20.0);
        plan.push((a, b, gain));
    }
    (plan, bin_hz)
}

fn analyse(
    pcm: &VecDeque<f32>,
    plan: &[(usize, usize, f32)],
    re: &mut [f32],
    im: &mut [f32],
    window: &[f32],
    out: &mut [f32],
) -> f32 {
    let n = FFT_SIZE;
    let start = pcm.len().saturating_sub(n);
    let mut sum_sq = 0.0f32;
    for (i, v) in pcm.iter().skip(start).enumerate() {
        sum_sq += *v * *v;
        re[i] = *v * window[i];
        im[i] = 0.0;
    }
    for i in pcm.len().min(n)..n {
        re[i] = 0.0;
        im[i] = 0.0;
    }
    let rms = (sum_sq / n as f32).sqrt();
    fft(re, im);
    for (i, &(a, b, gain)) in plan.iter().enumerate() {
        let mut peak = 0.0f32;
        for k in a..b {
            let m = (re[k] * re[k] + im[k] * im[k]).sqrt();
            if m > peak {
                peak = m;
            }
        }
        // Hann-windowed sine of amplitude A yields ~A*N/4 at its bin.
        let amp = peak * 4.0 / n as f32;
        let db = 20.0 * (amp * gain).max(1e-7).log10();
        let mapped = ((db - DB_FLOOR) / (DB_CEIL - DB_FLOOR)).clamp(0.0, 1.0);
        out[i] = mapped.powf(0.85);
    }
    rms
}

unsafe fn append_packet(
    data: *const u8,
    frames: usize,
    channels: usize,
    bits: u16,
    is_float: bool,
    pcm: &mut VecDeque<f32>,
) {
    if frames == 0 || channels == 0 {
        return;
    }
    let inv = 1.0 / channels as f32;
    if is_float && bits == 32 {
        let s = std::slice::from_raw_parts(data as *const f32, frames * channels);
        for f in 0..frames {
            let mut sum = 0.0f32;
            for c in 0..channels {
                sum += s[f * channels + c];
            }
            pcm.push_back(sum * inv);
        }
    } else if bits == 16 {
        let s = std::slice::from_raw_parts(data as *const i16, frames * channels);
        for f in 0..frames {
            let mut sum = 0.0f32;
            for c in 0..channels {
                sum += s[f * channels + c] as f32 / 32768.0;
            }
            pcm.push_back(sum * inv);
        }
    } else if bits == 32 {
        let s = std::slice::from_raw_parts(data as *const i32, frames * channels);
        for f in 0..frames {
            let mut sum = 0.0f32;
            for c in 0..channels {
                sum += s[f * channels + c] as f32 / 2147483648.0;
            }
            pcm.push_back(sum * inv);
        }
    } else if bits == 24 {
        let bytes = std::slice::from_raw_parts(data, frames * channels * 3);
        for f in 0..frames {
            let mut sum = 0.0f32;
            for c in 0..channels {
                let o = (f * channels + c) * 3;
                let v = i32::from_le_bytes([0, bytes[o], bytes[o + 1], bytes[o + 2]]) >> 8;
                sum += v as f32 / 8388608.0;
            }
            pcm.push_back(sum * inv);
        }
    } else {
        for _ in 0..frames {
            pcm.push_back(0.0);
        }
    }
}

unsafe fn capture_stream() -> windows::core::Result<()> {
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::CLSCTX_ALL;
    let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
    let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
    let format = client.GetMixFormat()?;
    let result = (|| -> windows::core::Result<()> {
        let tag = (*format).wFormatTag as u32;
        let bits = (*format).wBitsPerSample;
        let channels = (*format).nChannels.max(1) as usize;
        let sample_rate = (*format).nSamplesPerSec.max(8000);
        let mut is_float = tag == 3;
        if tag == 0xFFFE {
            let ext = &*(format as *const WAVEFORMATEXTENSIBLE);
            is_float = ext.SubFormat.data1 == 3;
        }
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            10_000_000,
            0,
            format,
            None,
        )?;
        let capture: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let (plan, _bin_hz) = band_plan(sample_rate);
        let mut pcm: VecDeque<f32> = VecDeque::with_capacity(FFT_SIZE * 2);
        let window: Vec<f32> = (0..FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (std::f32::consts::TAU * i as f32 / (FFT_SIZE - 1) as f32).cos()))
            .collect();
        let mut re = vec![0.0f32; FFT_SIZE];
        let mut im = vec![0.0f32; FFT_SIZE];
        let mut out = vec![0.0f32; BANDS];
        let mut last = Instant::now() - Duration::from_secs(1);
        while !STOP.load(Ordering::Relaxed) {
            loop {
                let frames = match capture.GetNextPacketSize() {
                    Ok(n) => n,
                    Err(_) => break,
                };
                if frames == 0 {
                    break;
                }
                let mut data: *mut u8 = std::ptr::null_mut();
                let mut nframes = 0_u32;
                let mut flags = 0_u32;
                if capture
                    .GetBuffer(&mut data, &mut nframes, &mut flags, None, None)
                    .is_err()
                {
                    break;
                }
                if !data.is_null() && nframes > 0 {
                    if flags == 0 {
                        append_packet(data, nframes as usize, channels, bits, is_float, &mut pcm);
                    } else {
                        for _ in 0..nframes {
                            pcm.push_back(0.0);
                        }
                    }
                }
                let _ = capture.ReleaseBuffer(nframes);
            }
            while pcm.len() > FFT_SIZE {
                pcm.pop_front();
            }
            if pcm.len() >= FFT_SIZE && last.elapsed() >= Duration::from_millis(14) {
                last = Instant::now();
                let rms = analyse(&pcm, &plan, &mut re, &mut im, &window, &mut out);
                let silent = rms < NOISE_FLOOR;
                SILENT.store(silent, Ordering::Relaxed);
                let published = if silent {
                    vec![0.0; BANDS]
                } else {
                    out.clone()
                };
                ANALYSIS.lock().unwrap_or_else(|e| e.into_inner()).bands = published;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        let _ = client.Stop();
        Ok(())
    })();
    CoTaskMemFree(Some(format as *const c_void));
    result
}

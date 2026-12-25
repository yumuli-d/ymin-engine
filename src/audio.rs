//! System-output level capture for the sound-wave widget.
//! A single worker thread opens a WASAPI loopback stream on the default render
//! endpoint and publishes short peak levels. The thread only exists while a
//! sound-wave widget window is visible.
use super::*;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) const BARS: usize = 512;
static LEVELS: Mutex<VecDeque<f32>> = Mutex::new(VecDeque::new());
static THREAD: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);
static STOP: AtomicBool = AtomicBool::new(false);

/// Most recent levels, oldest first, always exactly `BARS` values (zero padded).
pub(super) fn snapshot() -> Vec<f32> {
    let levels = LEVELS.lock().unwrap_or_else(|e| e.into_inner());
    let mut out = vec![0.0_f32; BARS];
    let len = levels.len().min(BARS);
    for (dst, value) in out[BARS - len..]
        .iter_mut()
        .zip(levels.iter().skip(levels.len() - len))
    {
        *dst = *value;
    }
    out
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
    LEVELS.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

fn capture_loop() {
    unsafe {
        let _ = CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        while !STOP.load(Ordering::Relaxed) {
            // Returns Ok(()) once STOP was requested; Err means the endpoint
            // or stream went away, so wait a little and try to re-open it.
            if capture_stream().is_err() {
                std::thread::sleep(std::time::Duration::from_millis(350));
            }
        }
        CoUninitialize();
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
        let mut smooth = 0.0_f32;
        while !STOP.load(Ordering::Relaxed) {
            let mut peak = 0.0_f32;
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
                if flags == 0 && !data.is_null() && nframes > 0 {
                    let count = nframes as usize * channels;
                    let sample_peak = if is_float {
                        if bits == 32 {
                            let samples = std::slice::from_raw_parts(data as *const f32, count);
                            samples.iter().fold(0.0_f32, |m, v| m.max(v.abs()))
                        } else if bits == 16 {
                            let samples = std::slice::from_raw_parts(data as *const i16, count);
                            samples
                                .iter()
                                .fold(0.0_f32, |m, v| m.max(*v as f32 / 32768.0))
                        } else {
                            0.0
                        }
                    } else if bits == 16 {
                        let samples = std::slice::from_raw_parts(data as *const i16, count);
                        samples
                            .iter()
                            .fold(0.0_f32, |m, v| m.max(*v as f32 / 32768.0))
                    } else if bits == 32 {
                        let samples = std::slice::from_raw_parts(data as *const i32, count);
                        samples
                            .iter()
                            .fold(0.0_f32, |m, v| m.max(*v as f32 / 2147483648.0))
                    } else if bits == 24 {
                        let mut m = 0.0_f32;
                        for i in 0..count {
                            let b = std::slice::from_raw_parts(data.add(i * 3), 3);
                            let value = i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8;
                            m = m.max((value as f32 / 8388608.0).abs());
                        }
                        m
                    } else {
                        0.0
                    };
                    peak = peak.max(sample_peak);
                }
                let _ = capture.ReleaseBuffer(nframes);
            }
            {
                let mut levels = LEVELS.lock().unwrap_or_else(|e| e.into_inner());
                let target = if peak < 0.0015 {
                    0.0
                } else {
                    peak.clamp(0.0, 1.0)
                };
                if target > smooth {
                    smooth += (target - smooth) * 0.45;
                } else {
                    smooth *= 0.88;
                }
                if smooth < 0.0005 {
                    smooth = 0.0;
                }
                levels.push_back(smooth);
                while levels.len() > BARS * 4 {
                    levels.pop_front();
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let _ = client.Stop();
        Ok(())
    })();
    CoTaskMemFree(Some(format as *const c_void));
    result
}

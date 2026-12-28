//! Open the input on demand on a worker thread. Release it before running TinyASR.
use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

pub const MAX_SECONDS: usize = 300;
#[derive(Default)]
pub struct Control {
    pub stop: AtomicBool,
    pub canceled: AtomicBool,
    pub live: AtomicBool,
    peak: AtomicU32,
    broken: AtomicBool,
}
impl Control {
    pub fn level(&self) -> f32 {
        // Peak since the previous refresh, with a gentle log curve for quiet voices.
        let v = f32::from_bits(self.peak.swap(0, Ordering::Relaxed));
        ((v * 46. + 1.).ln() / 3.2).clamp(0., 1.)
    }
    pub fn finish(&self) {
        self.stop.store(true, Ordering::SeqCst)
    }
    pub fn cancel(&self) {
        self.canceled.store(true, Ordering::SeqCst);
        self.finish()
    }
    pub fn is_canceled(&self) -> bool {
        self.canceled.load(Ordering::Acquire)
    }
}
pub fn devices() -> Vec<String> {
    let Ok(items) = cpal::default_host().input_devices() else {
        return Vec::new();
    };
    items.filter_map(|device| device.name().ok()).collect()
}
fn mono<T: SizedSample>(data: &[T], channels: usize, out: &mut Vec<f32>, limit: usize) -> f32
where
    f32: FromSample<T>,
{
    let mut peak = 0f32;
    for frame in data
        .chunks_exact(channels)
        .take(limit.saturating_sub(out.len()))
    {
        let sample = frame
            .iter()
            .map(|&v| <f32 as FromSample<T>>::from_sample_(v))
            .sum::<f32>()
            / (channels as f32);
        let sample = if sample.is_finite() {
            sample.clamp(-1., 1.)
        } else {
            0.
        };
        peak = peak.max(sample.abs());
        out.push(sample)
    }
    peak
}
fn stream<T: SizedSample>(
    dev: &Device,
    cfg: &StreamConfig,
    buffer: Arc<Mutex<Vec<f32>>>,
    control: Arc<Control>,
) -> Result<Stream, String>
where
    f32: FromSample<T>,
{
    let c = control.clone();
    let channels = cfg.channels as usize;
    // At most three seconds can be pending if the worker is starved. Never allocate
    // an unbounded queue in an audio callback, and surface a dropout as an error.
    let limit = cfg.sample_rate.0 as usize * 3;
    dev.build_input_stream(
        cfg,
        move |input: &[T], _| {
            if c.stop.load(Ordering::Relaxed) {
                return;
            }
            let Ok(mut buf) = buffer.lock() else {
                c.broken.store(true, Ordering::Release);
                return;
            };
            let peak = mono(input, channels, &mut buf, limit);
            c.peak.fetch_max(peak.to_bits(), Ordering::Relaxed);
            if buf.len() >= limit {
                c.broken.store(true, Ordering::Release)
            }
        },
        move |_| control.broken.store(true, Ordering::Release),
        None,
    )
    .map_err(|e| e.to_string())
}
/// Retain 16 kHz audio plus a small source-rate window. The overlaps keep the
/// windowed-sinc filter continuous even at 44.1 kHz or unusual device rates.
struct Chunks {
    rate: usize,
    stride: usize,
    margin: usize,
    left: usize,
    input: Vec<f32>,
    output: Vec<f32>,
}
impl Chunks {
    fn new(rate: u32) -> Self {
        let rate = rate as usize;
        // Make the margin an integer number of both input and output samples.
        let (mut a, mut b) = (rate, 16000);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        let exact = rate / a;
        let margin = rate.div_ceil(100).div_ceil(exact) * exact;
        Self {
            rate,
            // About 80 ms, aligned to both sample rates to avoid clock drift.
            stride: (rate * 2).div_ceil(25).div_ceil(exact) * exact,
            margin,
            left: 0,
            input: Vec::new(),
            output: Vec::new(),
        }
    }
    fn push(&mut self, block: &mut Vec<f32>) {
        if self.rate == 16000 {
            self.output.append(block);
            return;
        }
        self.input.append(block);
        while self.input.len() >= self.left + self.stride + self.margin {
            let count = self.left + self.stride + self.margin;
            let wave = tinyasr::lid::resample(&self.input[..count], self.rate as u32, 16000);
            let skip = self.left * 16000 / self.rate;
            let n = self.stride * 16000 / self.rate;
            self.output.extend_from_slice(&wave[skip..skip + n]);
            self.input.drain(..self.left + self.stride - self.margin);
            self.left = self.margin;
        }
    }
    fn finish(mut self) -> Vec<f32> {
        let tail = tinyasr::lid::resample(&self.input, self.rate as u32, 16000);
        self.output
            .extend_from_slice(&tail[self.left * 16000 / self.rate..]);
        self.output.truncate(MAX_SECONDS * 16000);
        self.output
    }
}
pub fn capture(selected: Option<&str>, control: &Arc<Control>) -> Result<Vec<f32>, String> {
    let mut audio = Vec::new();
    capture_into(selected, control, |mut block| audio.append(&mut block))?;
    if control.is_canceled() {
        audio.clear();
    }
    Ok(audio)
}

/// Deliver nonoverlapping 16 kHz blocks from the capture worker, never from
/// CPAL's real-time callback. A final short block includes the filter tail.
pub fn capture_into(
    selected: Option<&str>,
    control: &Arc<Control>,
    mut send: impl FnMut(Vec<f32>),
) -> Result<(), String> {
    #[cfg(unix)]
    if !crate::portable::microphone_access() {
        return Err("Microphone access".into());
    }
    if control.stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let host = cpal::default_host();
    let dev = match selected {
        Some(name) => host
            .input_devices()
            .ok()
            .and_then(|mut items| items.find(|d| d.name().as_deref() == Ok(name))),
        None => host.default_input_device(),
    }
    .ok_or_else(|| "Audio input".to_string())?;
    if control.stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let default = dev.default_input_config().map_err(|e| e.to_string())?;
    let cfg = default.config();
    let rate = cfg.sample_rate.0;
    if cfg.channels == 0 || !(8000..=384000).contains(&rate) {
        return Err("Audio format".to_owned());
    }
    let mut resampler = Chunks::new(rate);
    let mut block = Vec::with_capacity(rate as usize * 3);
    let buffer = Arc::new(Mutex::new(Vec::with_capacity(rate as usize * 3)));
    macro_rules! open {
        ($($format:ident:$type:ty),+) => {
            match default.sample_format(){
                $(SampleFormat::$format=>stream::<$type>(&dev,&cfg,buffer.clone(),control.clone()),)+
                other=>Err(format!("WASAPI · {other:?}"))
            }
        };
    }
    let stream = open!(F32:f32,I16:i16,U16:u16,I24:cpal::I24,I32:i32,U32:u32,F64:f64,I8:i8,U8:u8,I64:i64,U64:u64)?;
    if control.stop.load(Ordering::Acquire) {
        return Ok(());
    }
    stream.play().map_err(|e| e.to_string())?;
    control.live.store(true, Ordering::Release);
    let start = Instant::now();
    let mut last_input = start;
    let mut remaining = MAX_SECONDS * 16000;
    while !control.stop.load(Ordering::Acquire)
        && remaining > 0
        && !control.broken.load(Ordering::Acquire)
        && start.elapsed().as_secs() < MAX_SECONDS as u64
    {
        {
            let mut queue = buffer.lock().map_err(|_| "WASAPI")?;
            if !queue.is_empty() {
                std::mem::swap(&mut *queue, &mut block);
            }
        }
        if !block.is_empty() {
            last_input = Instant::now();
            resampler.push(&mut block);
            if resampler.output.len() >= 1280 {
                let mut ready = std::mem::take(&mut resampler.output);
                ready.truncate(remaining);
                remaining -= ready.len();
                send(ready);
            }
        } else if last_input.elapsed() > Duration::from_secs(5) {
            control.broken.store(true, Ordering::Release);
            break;
        }
        std::thread::sleep(Duration::from_millis(6));
    }
    control.live.store(false, Ordering::Release);
    control.finish();
    drop(stream);
    if control.broken.load(Ordering::Acquire) {
        return Err("WASAPI".into());
    }
    if control.is_canceled() {
        return Ok(());
    }
    let mut samples = std::mem::take(&mut *buffer.lock().map_err(|_| "WASAPI")?);
    resampler.push(&mut samples);
    let mut tail = resampler.finish();
    tail.truncate(remaining);
    if !tail.is_empty() {
        send(tail);
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocked_resampling_matches_one_pass_at_chunk_boundaries() {
        for rate in [8000, 16000, 22050, 44100, 48000, 96000, 192000] {
            let data = (0..rate * 3 + 333)
                .map(|i| (i as f32 * 0.072).sin() * 0.72)
                .collect::<Vec<_>>();
            let mut stream = Chunks::new(rate);
            for block in data.chunks(479) {
                stream.push(&mut block.to_vec());
            }
            let expected = tinyasr::lid::resample(&data, rate, 16000);
            let actual = stream.finish();
            assert_eq!(actual.len(), expected.len(), "device rate: {rate}");
            assert!(actual == expected, "resampling mismatch at {rate} Hz");
        }
    }
    #[test]
    fn stereo_to_mono_limits_and_sanitizes() {
        let mut out = vec![];
        let p = mono(
            &[0.5f32, 1., -0.8, 0.6, f32::NAN, 0., 1., 1.],
            2,
            &mut out,
            3,
        );
        assert_eq!(p, 0.75);
        assert_eq!(out.len(), 3);
        assert!(out[1] < 0.);
        assert_eq!(out[2], 0.);
        mono(&[1i16, 2], 2, &mut out, 3);
        assert_eq!(out.len(), 3);
    }
    #[test]
    fn resampling_keeps_length() {
        let input = vec![0.25f32; 48000];
        let res = tinyasr::lid::resample(&input, 48000, 16000);
        assert_eq!(res.len(), 16000);
        assert!((res[100] - 0.25).abs() < 0.001);
    }
}

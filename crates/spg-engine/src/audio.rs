//! PC-speaker metronome replacement: short sine clicks on the default audio output
//! (manual p.168: accented / unaccented frequency + duration).
//!
//! Clicks carry the host time they should be heard at. The output callback places them
//! by the stream's own timestamps (when its first frame will reach the speaker), so the
//! output latency is compensated; the engine sends them well ahead (`LOOKAHEAD_NS`).

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_channel::{Receiver, Sender};
use spg_midi::{host_now, host_to_nanos};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// How far ahead the engine schedules speaker clicks.
pub const LOOKAHEAD_NS: u64 = 150_000_000;

#[derive(Clone, Copy, Debug)]
pub struct Click {
    /// Host time when the click should sound.
    pub host: u64,
    pub freq: f32,
    pub dur_ms: u32,
}

enum Msg {
    Click(Click),
    /// Drop clicks that haven't started (transport stopped).
    Cancel,
}

pub struct Clicker {
    tx: Sender<Msg>,
    /// Output latency measured by the callback (ns): callback to speaker.
    latency: Arc<AtomicU64>,
    _stream: cpal::Stream,
}

struct Voice {
    delay: i64,
    remaining: i64,
    total: i64,
    phase: f32,
    step: f32,
}

impl Clicker {
    /// Open the default output device. Returns None if no audio device is available.
    pub fn new() -> Option<Clicker> {
        let host = cpal::default_host();
        let dev = host.default_output_device()?;
        let cfg = dev.default_output_config().ok()?.config();
        let sr = cfg.sample_rate as f64;
        let ch = cfg.channels as usize;
        let (tx, rx): (Sender<Msg>, Receiver<Msg>) = crossbeam_channel::unbounded();
        let latency = Arc::new(AtomicU64::new(20_000_000));
        let lat = latency.clone();
        let mut voices: Vec<Voice> = Vec::new();
        let stream = dev
            .build_output_stream::<f32, _, _>(
                cfg,
                move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                    let now = host_now();
                    // Frame 0 of this buffer is heard `l` ns from now.
                    let ts = info.timestamp();
                    let l = ts.playback.duration_since(ts.callback).as_nanos() as u64;
                    lat.store(l, Ordering::Relaxed);
                    while let Ok(m) = rx.try_recv() {
                        match m {
                            Msg::Cancel => voices.retain(|v| v.delay <= 0),
                            Msg::Click(c) => {
                                let ahead = if c.host > now { host_to_nanos(c.host - now) as i64 } else { -(host_to_nanos(now - c.host) as i64) };
                                let delay = ((ahead - l as i64).max(0) as f64 * sr / 1e9) as i64;
                                let total = (c.dur_ms as f64 * sr / 1000.0) as i64;
                                voices.push(Voice { delay, remaining: total, total, phase: 0.0, step: (c.freq as f64 * std::f64::consts::TAU / sr) as f32 });
                            }
                        }
                    }
                    let frames = out.len() / ch.max(1);
                    for f in 0..frames {
                        let mut s = 0.0f32;
                        for v in voices.iter_mut() {
                            if v.delay > 0 {
                                v.delay -= 1;
                                continue;
                            }
                            if v.remaining > 0 {
                                // Square-ish tone like a PC speaker, with a short fade-out.
                                let env = (v.remaining as f32 / v.total.max(1) as f32).min(1.0);
                                s += if v.phase.sin() >= 0.0 { 0.25 } else { -0.25 } * env;
                                v.phase = (v.phase + v.step) % std::f32::consts::TAU;
                                v.remaining -= 1;
                            }
                        }
                        // Only the first stereo pair (1/2); multichannel interfaces
                        // (e.g. 192-channel MADI) stay silent on the other outputs.
                        for c in 0..ch {
                            out[f * ch + c] = if c < 2 { s } else { 0.0 };
                        }
                    }
                    voices.retain(|v| v.remaining > 0);
                },
                |_| {},
                None,
            )
            .ok()?;
        stream.play().ok()?;
        Some(Clicker { tx, latency, _stream: stream })
    }

    pub fn click(&self, c: Click) {
        let _ = self.tx.send(Msg::Click(c));
    }

    pub fn cancel(&self) {
        let _ = self.tx.send(Msg::Cancel);
    }

    /// Output latency (ns) as last measured.
    pub fn latency_ns(&self) -> u64 {
        self.latency.load(Ordering::Relaxed)
    }
}

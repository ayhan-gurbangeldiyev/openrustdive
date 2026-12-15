//! Core Audio streams. No file or network operations in the callbacks.
use super::voice::{Result, Shared};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{Arc, atomic::Ordering};
use tokio::sync::mpsc;

pub const FRAME: usize = 320;
pub type Samples = [i16; FRAME];
pub type Playback = (usize, Vec<i16>);

struct Downmix {
    rate: u32,
    phase: u32,
    sum: f32,
    count: u32,
    frame: Samples,
    used: usize,
}
impl Downmix {
    fn new(rate: u32) -> Self {
        Self {
            rate,
            phase: 0,
            sum: 0.,
            count: 0,
            frame: [0; FRAME],
            used: 0,
        }
    }
    fn push(&mut self, x: f32) -> Option<Samples> {
        self.sum += x;
        self.count += 1;
        self.phase += 16000;
        if self.phase < self.rate {
            return None;
        }
        self.phase -= self.rate;
        self.frame[self.used] = ((self.sum / self.count as f32).clamp(-1., 1.) * 32767.) as i16;
        self.used += 1;
        self.sum = 0.;
        self.count = 0;
        if self.used == FRAME {
            self.used = 0;
            Some(self.frame)
        } else {
            None
        }
    }
}

// Gemini returns mono PCM at 24 kHz. Keep a small reserve across uneven
// deliveries. Do not grow the staging buffer on the output thread.
const SOURCE: u32 = 24_000;
const RESERVE: usize = 24 * 60;
struct Player {
    queue: mpsc::Receiver<Playback>,
    current: std::vec::IntoIter<i16>,
    pending: std::collections::VecDeque<i16>,
    generation: usize,
    phase: u32,
    running: bool,
    waited: usize,
    target: usize,
    #[cfg(test)]
    rendered: usize,
}
impl Player {
    fn new(queue: mpsc::Receiver<Playback>) -> Self {
        Self {
            queue,
            current: Vec::new().into_iter(),
            pending: std::collections::VecDeque::with_capacity(RESERVE + 2),
            generation: 0,
            phase: 0,
            running: false,
            waited: 0,
            target: RESERVE,
            #[cfg(test)]
            rendered: 0,
        }
    }
    fn fill(&mut self, limit: usize) {
        while self.pending.len() < limit {
            if self.current.len() == 0 {
                let Ok((id, data)) = self.queue.try_recv() else {
                    break;
                };
                if id != self.generation {
                    continue;
                }
                self.current = data.into_iter();
            }
            let take = (limit - self.pending.len()).min(self.current.len());
            self.pending.extend(self.current.by_ref().take(take));
        }
    }
    fn render(&mut self, output: &mut [f32], channels: usize, rate: u32, state: &Shared) {
        #[cfg(test)]
        {
            self.rendered = 0;
        }
        output.fill(0.);
        if state.stop.load(Ordering::Acquire) {
            return;
        }
        let epoch = state.epoch.load(Ordering::Acquire);
        if self.generation != epoch {
            self.pending.clear();
            self.current = Vec::new().into_iter();
            self.generation = epoch;
            self.phase = 0;
            self.running = false;
            self.waited = 0;
        }
        if !self.running {
            self.fill(self.target.max(2));
            if self.pending.is_empty() {
                return;
            }
            // Flush short replies on completion. Bound startup even if the
            // server delays its turnComplete event.
            if self.pending.len() < self.target
                && state.speaking.load(Ordering::Acquire)
                && self.waited * 1000 < rate as usize * 80
            {
                self.waited += output.len() / channels;
                return;
            }
            state
                .wait_ms
                .store(self.waited * 1000 / rate as usize, Ordering::Relaxed);
            self.waited = 0;
            self.running = true;
        }
        for frame in output.chunks_exact_mut(channels) {
            if self.pending.len() < 2 {
                self.fill(RESERVE)
            }
            let Some(&a) = self.pending.front() else {
                if state.speaking.load(Ordering::Acquire) {
                    state.gaps.fetch_add(1, Ordering::Relaxed);
                }
                self.running = false;
                self.phase = 0;
                return;
            };
            let b = self.pending.get(1).copied().unwrap_or(a);
            let t = self.phase as f32 / rate as f32;
            #[cfg(test)]
            {
                self.rendered += 1;
            }
            frame.fill((a as f32 + t * (b as f32 - a as f32)) / 32768.);
            self.phase += SOURCE;
            if self.phase >= rate {
                self.phase -= rate;
                self.pending.pop_front();
            }
        }
    }
}

pub fn streams(
    shared: &Arc<Shared>,
    tx: mpsc::Sender<Samples>,
    rx: mpsc::Receiver<Playback>,
) -> Result<(cpal::Stream, cpal::Stream)> {
    let host = cpal::default_host();
    let mic = host.default_input_device().ok_or("Mikrofon bulunamadı.")?;
    let speaker = host
        .default_output_device()
        .ok_or("Ses çıkışı bulunamadı.")?;
    let input = mic
        .default_input_config()
        .map_err(|_| "Mikrofon açılamadı.")?;
    let output = speaker
        .default_output_config()
        .map_err(|_| "Ses çıkışı açılamadı.")?;
    if input.sample_format() != cpal::SampleFormat::F32
        || output.sample_format() != cpal::SampleFormat::F32
        || input.sample_rate().0 < 16000
        || output.sample_rate().0 < 24000
    {
        return Err("Mac’in yerleşik ses aygıtlarını seçin.");
    }
    let fail = || {
        let state = shared.clone();
        move |_: cpal::StreamError| state.failed.store(true, Ordering::Release)
    };
    let mut mono = Downmix::new(input.sample_rate().0);
    let channels = input.channels() as usize;
    let state = shared.clone();
    let input = mic
        .build_input_stream(
            &input.config(),
            move |data: &[f32], _| {
                if state.stop.load(Ordering::Acquire) {
                    return;
                }
                for frame in data.chunks_exact(channels) {
                    if let Some(pcm) = mono.push(frame.iter().sum::<f32>() / channels as f32) {
                        state.level.store(
                            pcm.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0) as usize,
                            Ordering::Relaxed,
                        );
                        if tx.try_send(pcm).is_err() {
                            state.failed.store(true, Ordering::Release);
                            return;
                        }
                    }
                }
            },
            fail(),
            None,
        )
        .map_err(|_| "Mikrofon başlatılamadı.")?;
    let state = shared.clone();
    let channels = output.channels() as usize;
    let rate = output.sample_rate().0;
    let mut player = Player::new(rx);
    let output = speaker
        .build_output_stream(
            &output.config(),
            move |data: &mut [f32], _| player.render(data, channels, rate, &state),
            fail(),
            None,
        )
        .map_err(|_| "Ses çıkışı başlatılamadı.")?;
    output.play().map_err(|_| "Hoparlör açılamadı.")?;
    input.play().map_err(|_| "Mikrofon açılamadı.")?;
    Ok((input, output))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input_rates() {
        for rate in [16000, 44100, 48000] {
            let mut mix = Downmix::new(rate);
            let frames = (0..rate).filter_map(|_| mix.push(0.5)).collect::<Vec<_>>();
            assert_eq!(frames.len(), 50);
            assert!(frames.iter().flatten().all(|&s| s == 16383));
        }
    }
    #[test]
    fn interruption_drops_pending_audio() {
        let (tx, rx) = mpsc::channel(4);
        tx.try_send((0, vec![900; 12])).unwrap();
        tx.try_send((0, vec![800; 12])).unwrap();
        let mut p = Player::new(rx);
        let state = Shared::default();
        let mut out = [0.; 8];
        p.render(&mut out, 2, 48000, &state);
        assert!(out[0] > 0.);
        state.epoch.store(1, Ordering::Release);
        p.render(&mut out, 2, 48000, &state);
        assert_eq!(out, [0.; 8]);
        tx.try_send((1, vec![700; 12])).unwrap();
        state.stop.store(true, Ordering::Release);
        p.render(&mut out, 2, 48000, &state);
        assert_eq!(out, [0.; 8]);
    }

    #[test]
    fn uneven_network_trace() {
        // Six 20 ms blocks. Delay blocks 2 and 4 by 20 ms.
        for rate in [24000, 44100, 48000] {
            for target in [0, RESERVE] {
                let (tx, rx) = mpsc::channel(12);
                let mut player = Player::new(rx);
                player.target = target;
                let state = Shared::default();
                state.speaking.store(true, Ordering::Release);
                let mut out = vec![0.; rate as usize / 100];
                let mut first = None;
                let mut lost = 0;
                let mut samples = 0;
                for tick in 0..24 {
                    for when in [0, 4, 4, 8, 8, 10] {
                        if tick == when {
                            tx.try_send((0, vec![1000; 480])).unwrap();
                        }
                    }
                    if tick == 10 {
                        state.speaking.store(false, Ordering::Release);
                    }
                    player.render(&mut out, 1, rate, &state);
                    if out[0] > 0. {
                        first.get_or_insert(tick * 10);
                        samples += out.len();
                    } else if first.is_some() && samples < rate as usize * 120 / 1000 {
                        lost += 10;
                    }
                }
                println!(
                    "rate={rate} target={}ms start={first:?} gaps={lost}ms",
                    target / 24
                );
                assert_eq!(samples, rate as usize * 120 / 1000);
                assert_eq!(lost, if target == 0 { 20 } else { 0 });
                assert_eq!(first, Some(if target == 0 { 0 } else { 40 }));
            }
        }
    }
    #[test]
    fn smooth_and_drain_short_turn() {
        let (tx, rx) = mpsc::channel(1);
        tx.try_send((0, vec![0, 16384])).unwrap();
        let mut player = Player::new(rx);
        let mut out = [0.; 6];
        player.render(&mut out, 1, 48000, &Shared::default());
        assert_eq!(out, [0., 0.25, 0.5, 0.5, 0., 0.]);
    }
}

#[cfg(test)]
mod device_test;

#[cfg(test)]
mod live_probe;

//! Core Audio streams. No file or network operations in the callbacks.
use super::voice::{Result, Shared};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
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

struct Player {
    queue: mpsc::Receiver<Playback>,
    current: std::vec::IntoIter<i16>,
    generation: usize,
    phase: u32,
    sample: f32,
}
impl Player {
    fn new(queue: mpsc::Receiver<Playback>) -> Self {
        Self {
            queue,
            current: Vec::new().into_iter(),
            generation: 0,
            phase: 0,
            sample: 0.,
        }
    }
    fn render(
        &mut self,
        output: &mut [f32],
        channels: usize,
        rate: u32,
        epoch: &AtomicUsize,
        stop: &AtomicBool,
    ) {
        output.fill(0.);
        if stop.load(Ordering::Acquire) {
            return;
        }
        let generation = epoch.load(Ordering::Acquire);
        if self.generation != generation {
            self.current = Vec::new().into_iter();
            self.generation = generation;
            self.phase = 0;
        }
        for frame in output.chunks_exact_mut(channels) {
            if self.phase < 24000 {
                while self.current.len() == 0 {
                    let Ok((id, data)) = self.queue.try_recv() else {
                        return;
                    };
                    if id == generation {
                        self.current = data.into_iter();
                    }
                }
                self.sample = self.current.next().unwrap_or_default() as f32 / 32768.;
            }
            frame.fill(self.sample);
            self.phase += 24000;
            if self.phase >= rate {
                self.phase -= rate;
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
            move |data: &mut [f32], _| {
                player.render(data, channels, rate, &state.epoch, &state.stop)
            },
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
        let epoch = AtomicUsize::new(0);
        let stopped = AtomicBool::new(false);
        let mut out = [0.; 8];
        p.render(&mut out, 2, 48000, &epoch, &stopped);
        assert!(out[0] > 0.);
        epoch.store(1, Ordering::Release);
        p.render(&mut out, 2, 48000, &epoch, &stopped);
        assert_eq!(out, [0.; 8]);
        tx.try_send((1, vec![700; 12])).unwrap();
        stopped.store(true, Ordering::Release);
        p.render(&mut out, 2, 48000, &epoch, &stopped);
        assert_eq!(out, [0.; 8]);
    }
}

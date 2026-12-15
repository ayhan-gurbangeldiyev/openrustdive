//! Explicit paid probe, never part of CI or the shipped binary.
//! Fixed locally synthesized speech only. Never records a microphone.
use super::*;
use crate::voice::{self, Mode};
use futures_util::{SinkExt, StreamExt};
use std::time::{Duration, Instant};

fn fixture() -> Vec<Samples> {
    let file = std::process::Command::new("/usr/bin/mktemp")
        .args(["-d", "-t", "ord-voice"])
        .output()
        .unwrap();
    assert!(file.status.success());
    let dir = std::path::PathBuf::from(std::str::from_utf8(&file.stdout).unwrap().trim());
    let wav = dir.join("sample.wav");
    let ok = std::process::Command::new("/usr/bin/say")
        .args([
            "-v",
            "Yelda",
            "--file-format=WAVE",
            "--data-format=LEI16@16000",
            "-o",
        ])
        .arg(&wav)
        .arg("Lütfen Türkçe olarak sadece birden beşe kadar say.")
        .status()
        .unwrap();
    assert!(ok.success());
    let data = std::fs::read(&wav).unwrap();
    std::fs::remove_file(wav).unwrap();
    std::fs::remove_dir(dir).unwrap();
    assert_eq!(&data[..4], b"RIFF");
    let mut i = 12;
    let mut valid = false;
    while i + 8 <= data.len() {
        let id = &data[i..i + 4];
        let n = u32::from_le_bytes(data[i + 4..i + 8].try_into().unwrap()) as usize;
        let bytes = &data[i + 8..i + 8 + n];
        if id == b"fmt " {
            valid = bytes[..8] == [1, 0, 1, 0, 128, 62, 0, 0] && bytes[14..16] == [16, 0];
        }
        if id == b"data" && valid {
            let mut frames = Vec::new();
            for chunk in bytes.chunks(FRAME * 2) {
                let mut pcm = [0; FRAME];
                for (s, b) in pcm.iter_mut().zip(chunk.as_chunks::<2>().0) {
                    *s = i16::from_le_bytes(*b);
                }
                frames.push(pcm);
            }
            while frames
                .last()
                .is_some_and(|f| f.iter().all(|s| s.unsigned_abs() < 300))
            {
                frames.pop();
            }
            assert!((25..=300).contains(&frames.len()));
            return frames;
        }
        i += 8 + n + n % 2;
    }
    panic!("unexpected audio format")
}
#[test]
#[ignore = "Live Gemini API with billed quota and a locally saved key. Never automate in CI."]
fn turkish_live_probe() {
    assert_eq!(
        std::env::var("ORD_FIXED_SPEECH_PROBE").as_deref(),
        Ok("yes")
    );
    let frames = fixture();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async{
        let session=Shared::default();
        let mut socket=voice::connect(&session,Mode::Talk).await.unwrap();
        println!("setup_ms={} input_ms={}",session.setup_ms.load(Ordering::Relaxed),frames.len()*20);
        let device=cpal::default_host().default_output_device().unwrap();
        let cfg=device.default_output_config().unwrap();
        let rate=cfg.sample_rate().0 as usize;
        let ch=cfg.channels() as usize;
        assert!(rate>=24000 && cfg.sample_format()==cpal::SampleFormat::F32);
        println!("trial,first_packet_ms,first_pcm_ms,first_signal_ms,gap_count,gap_ms,reply_ms");
        for trial in 1..=5 {
            let state=Arc::new(Shared::default());
            let (tx,rx)=mpsc::channel(96);
            let mut player=Player::new(rx);
            let (clock,mut ticks)=mpsc::channel(512);
            let shared=state.clone();
            let err=state.clone();
            let output=device.build_output_stream(&cfg.config(),move |out:&mut[f32],_|{
                let at=Instant::now();
                player.render(out,ch,rate as u32,&shared);
                let signal=out.chunks_exact(ch).position(|f|f[0].abs()>0.01);
                out.fill(0.);
                if clock.try_send((at,player.rendered,out.len()/ch,signal)).is_err(){shared.failed.store(true,Ordering::Release);}
            },move |_|err.failed.store(true,Ordering::Release),None).unwrap();
            output.play().unwrap();
            let mut pace=tokio::time::interval(Duration::from_millis(20));
            pace.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            let (mut i,mut gap,mut gaps,mut missed,mut total)=(0,0,0,0,0);
            let (mut end,mut packet,mut pcm,mut signal,mut last)=(None,None,None,None,None);
            let deadline=Instant::now()+Duration::from_secs(18);
            loop{
                assert!(Instant::now()<deadline && !state.failed.load(Ordering::Acquire),"device error or timeout");
                tokio::select!{
                _=pace.tick()=>{
                    socket.send(voice::packet(frames.get(i).copied().unwrap_or([0;FRAME]))).await.unwrap();
                    i+=1;
                    if i==frames.len(){end=Some(Instant::now());}
                }
                msg=socket.next()=>{
                    if let Some(v)=voice::decode(msg.expect("closed").unwrap()).unwrap(){
                        if v["serverContent"]["modelTurn"]["parts"].as_array().is_some_and(|pp|pp.iter().any(|p|p.get("inlineData").is_some())) {packet.get_or_insert(Instant::now());}
                        voice::process(&v,&state,&tx).unwrap();
                        assert_eq!(state.epoch.load(Ordering::Acquire),0,"unexpected interruption");
                    }
                }
                tick=ticks.recv()=>{
                    let (at,n,len,loud)=tick.unwrap();
                    if n>0 {
                        pcm.get_or_insert(at);
                        if let Some(offset)=loud {signal.get_or_insert(at+Duration::from_secs_f64(offset as f64/rate as f64));}
                        last=Some(at);
                        if gap>0 {missed+=gap;gaps+=1;gap=0;}
                        total+=n;
                    }
                    if pcm.is_some(){gap+=len-n;}
                    if state.replies.load(Ordering::Acquire)>0 && last.is_some_and(|t|at.saturating_duration_since(t)>Duration::from_millis(180)){break}
                }
                }
            }
            let end=end.expect("early reply");
            let ms=|t:Option<Instant>|t.expect("missing audio").checked_duration_since(end).expect("overlap").as_millis();
            println!("{trial},{},{},{},{gaps},{:.2},{}",ms(packet),ms(pcm),ms(signal),missed as f64*1000./rate as f64,total*1000/rate);
            drop(output);
        }
        let _=socket.close(None).await;
    });
}

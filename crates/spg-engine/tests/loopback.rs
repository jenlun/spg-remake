//! End-to-end timing test: engine -> virtual "SPG Out" -> separate CoreMIDI client.
//! Measures inter-onset intervals of a 16th-note stream against the expected tempo.

use spg_core::model::{Event, Measure};
use spg_core::{Song, TimeSig};
use spg_engine::{Cmd, EngineCfg, PlaySpec, Transport};
use spg_midi::{host_now, host_to_nanos, OutAssign, PortConfig};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Each engine creates virtual ports named "SPG Out"/"SPG In"; run these tests one at a time.
static SERIAL: Mutex<()> = Mutex::new(());

/// Unique virtual port names so a running `spg` does not interfere.
fn unique_ports() -> (String, String) {
    let sfx = format!(" test{}", std::process::id());
    // SAFETY: tests that touch the env hold SERIAL.
    unsafe { std::env::set_var("SPG_PORT_SUFFIX", &sfx) };
    (format!("SPG Out{sfx}"), format!("SPG In{sfx}"))
}

/// Hosted CI runners have no usable CoreMIDI timing; these tests run on a real Mac.
fn on_ci() -> bool {
    std::env::var_os("CI").is_some()
}

#[test]
fn virtual_port_timing() {
    if on_ci() {
        return;
    }
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (out_name, _) = unique_ports();
    let ports = PortConfig { outputs: vec![OutAssign::Virtual], inputs: vec![] };
    let engine = spg_engine::start(ports, EngineCfg::default());
    std::thread::sleep(Duration::from_millis(200));
    if let Some(e) = engine.status().last_error {
        eprintln!("skipping: {e}");
        return;
    }
    // Listener client connected to SPG Out.
    let client = coremidi::Client::new("spg-test-listener").unwrap();
    let got: Arc<Mutex<Vec<(u64, Vec<u8>)>>> = Arc::new(Mutex::new(Vec::new()));
    let g = got.clone();
    #[allow(deprecated)]
    let port = client
        .input_port("listen", move |pl| {
            let now = host_now();
            for p in pl.iter() {
                g.lock().unwrap().push((now, p.data().to_vec()));
            }
        })
        .unwrap();
    let src = coremidi::Sources.into_iter().find(|s| s.display_name().as_deref() == Some(out_name.as_str())).expect("SPG Out source");
    port.connect_source(&src).unwrap();

    // 2 bars of 16ths at 120 BPM (125 ms apart).
    let mut song = Song::new(2);
    song.tempo = 120;
    let evs: Vec<Event> = (0..16).map(|i| Event::note(i * 48, 60, 100, 24)).collect();
    song.tracks[0].measures = vec![Measure { ts: TimeSig::new(4, 4), events: evs.clone() }, Measure { ts: TimeSig::new(4, 4), events: evs }];
    engine.send(Cmd::SetSong(Arc::new(song)));
    engine.send(Cmd::Play(PlaySpec { from: 0, lead_in: 0, stop_at: None, loop_range: false, send_init: false, record: None, current_track: 0 }));
    std::thread::sleep(Duration::from_millis(100));
    while engine.status().transport != Transport::Stopped {
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(100));
    let ons: Vec<u64> = got.lock().unwrap().iter().filter(|(_, b)| b.first() == Some(&0x90)).map(|(t, _)| *t).collect();
    assert_eq!(ons.len(), 32, "expected 32 note-ons");
    let mut max_dev = 0i64;
    for w in ons.windows(2) {
        let ms = host_to_nanos(w[1] - w[0]) as i64;
        max_dev = max_dev.max((ms - 125_000_000).abs());
    }
    let total = host_to_nanos(ons[31] - ons[0]) as f64 / 1e6;
    println!("max interval deviation: {:.3} ms, total span {:.2} ms (expected 3875)", max_dev as f64 / 1e6, total);
    assert!((total - 3875.0).abs() < 3.0, "tempo drift");
    assert!(max_dev < 3_000_000, "jitter too high: {max_dev} ns");
}

#[test]
fn record_from_virtual_input() {
    if on_ci() {
        return;
    }
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (_, in_name) = unique_ports();
    use spg_engine::{Notice, RecSpec};
    use spg_midi::InAssign;
    let ports = PortConfig { outputs: vec![OutAssign::None], inputs: vec![InAssign::Virtual] };
    let engine = spg_engine::start(ports, EngineCfg::default());
    std::thread::sleep(Duration::from_millis(200));
    if engine.status().last_error.is_some() {
        return;
    }
    let mut song = Song::new(2);
    song.tempo = 120;
    engine.send(Cmd::SetSong(Arc::new(song)));
    let client = coremidi::Client::new("spg-test-sender").unwrap();
    let out = client.output_port("send").unwrap();
    let dest = coremidi::Destinations.into_iter().find(|d| d.display_name().as_deref() == Some(in_name.as_str())).expect("SPG In");
    let rec = RecSpec { track: 0, from_bar: 0, from_tick: 0, input_port: None, punch: None, multi: None, punch_bars: None };
    engine.send(Cmd::Play(PlaySpec { from: 0, lead_in: 0, stop_at: None, loop_range: false, send_init: false, record: Some(rec), current_track: 0 }));
    std::thread::sleep(Duration::from_millis(50));
    // Find when playback started (tick 0) by reading the status, then send notes timed against it.
    let t0 = host_now();
    let tick0 = engine.status().tick;
    let ms = |m: u64| t0 + spg_midi::nanos_to_host(m * 1_000_000);
    // At 120 BPM, 192 PPQ: 1 ms = 0.384 ticks. Send note at +250 ms, off at +500 ms (timestamped).
    let on = coremidi::PacketBuffer::new(ms(250), &[0x90, 64, 100]);
    let off = coremidi::PacketBuffer::new(ms(500), &[0x80, 64, 0]);
    out.send(&dest, &on).unwrap();
    out.send(&dest, &off).unwrap();
    std::thread::sleep(Duration::from_millis(800));
    engine.send(Cmd::Stop);
    let mut recorded = None;
    for _ in 0..50 {
        if let Ok(Notice::Recorded { msgs, .. }) = engine.notices.recv_timeout(Duration::from_millis(100)) {
            recorded = Some(msgs);
            break;
        }
    }
    let msgs = recorded.expect("recorded notice");
    let on_tick = msgs.iter().find(|m| m.bytes[0] == 0x90).unwrap().tick;
    let off_tick = msgs.iter().find(|m| m.bytes[0] == 0x80).unwrap().tick;
    println!("tick0 {tick0}, on {on_tick:.2}, off {off_tick:.2}");
    // Duration must be exactly 250 ms = 96 ticks (timestamps, not arrival time).
    assert!(((off_tick - on_tick) - 96.0).abs() < 1.0, "duration {}", off_tick - on_tick);
}

#[test]
fn follows_external_midi_clock() {
    if on_ci() {
        return;
    }
    use spg_engine::ClockIn;
    use spg_midi::InAssign;
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (out_name, in_name) = unique_ports();
    let ports = PortConfig { outputs: vec![OutAssign::Virtual], inputs: vec![InAssign::Virtual] };
    let cfg = EngineCfg { clock_in: ClockIn::NoSpp, ..EngineCfg::default() };
    let engine = spg_engine::start(ports, cfg);
    std::thread::sleep(Duration::from_millis(200));
    if engine.status().last_error.is_some() {
        return;
    }
    let client = coremidi::Client::new("spg-test-clock").unwrap();
    let got: Arc<Mutex<Vec<(u64, Vec<u8>)>>> = Arc::new(Mutex::new(Vec::new()));
    let g = got.clone();
    #[allow(deprecated)]
    let listen = client
        .input_port("listen", move |pl| {
            for p in pl.iter() {
                g.lock().unwrap().push((p.timestamp().max(host_now()), p.data().to_vec()));
            }
        })
        .unwrap();
    let src = coremidi::Sources.into_iter().find(|s| s.display_name().as_deref() == Some(out_name.as_str())).unwrap();
    listen.connect_source(&src).unwrap();
    let out = client.output_port("send").unwrap();
    let dest = coremidi::Destinations.into_iter().find(|d| d.display_name().as_deref() == Some(in_name.as_str())).unwrap();
    // Song at 120 BPM internally; the external clock runs at 100 BPM.
    let mut song = Song::new(2);
    song.tempo = 120;
    let evs: Vec<Event> = (0..16).map(|i| Event::note(i * 48, 60, 100, 24)).collect();
    song.tracks[0].measures = vec![Measure { ts: TimeSig::new(4, 4), events: evs }];
    engine.send(Cmd::SetSong(Arc::new(song)));
    engine.send(Cmd::Play(PlaySpec { from: 0, lead_in: 0, stop_at: None, loop_range: false, send_init: false, record: None, current_track: 0 }));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(engine.status().transport, Transport::WaitingSync);
    // Clock pulses are sent just in time (virtual destinations deliver immediately).
    let t0 = host_now() + spg_midi::nanos_to_host(50_000_000);
    let at = |ms: u64| t0 + spg_midi::nanos_to_host(ms * 1_000_000);
    while host_now() < at(0) {
        std::thread::sleep(Duration::from_micros(200));
    }
    out.send(&dest, &coremidi::PacketBuffer::new(0, &[0xFA])).unwrap();
    for i in 0..100u64 {
        while host_now() < at(i * 25) {
            std::thread::sleep(Duration::from_micros(200));
        }
        out.send(&dest, &coremidi::PacketBuffer::new(0, &[0xF8])).unwrap();
    }
    out.send(&dest, &coremidi::PacketBuffer::new(0, &[0xFC])).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let ons: Vec<u64> = got.lock().unwrap().iter().filter(|(_, b)| b.first() == Some(&0x90)).map(|(t, _)| *t).collect();
    // 100 clocks = 4.17 beats -> about 16 sixteenths.
    assert!(ons.len() >= 14, "only {} notes", ons.len());
    let iv: Vec<f64> = ons.windows(2).map(|w| host_to_nanos(w[1] - w[0]) as f64 / 1e6).collect();
    let tail = &iv[4..iv.len() - 1];
    let avg = tail.iter().sum::<f64>() / tail.len() as f64;
    println!("16th intervals following 100 BPM clock: avg {avg:.1} ms (expected 150), {iv:?}");
    assert!((avg - 150.0).abs() < 6.0, "avg interval {avg}");
}

//! midi-capture [SECONDS] : a CoreMIDI virtual destination "SPG Capture" that prints every
//! byte it receives as hex, one packet per line ("+ms: bytes"). Used to see what the
//! original SpG sends from DOSBox-X (MPU-401 → coremidi) — e.g. Librarian SysEx.

use std::io::Write;
use std::time::{Duration, Instant};

fn main() {
    let secs: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let client = coremidi::Client::new("midi-capture").expect("CoreMIDI client");
    let start = Instant::now();
    let _dest = client
        .virtual_destination("SPG Capture", move |pl: &coremidi::PacketList| {
            let mut out = std::io::stdout().lock();
            for p in pl.iter() {
                let hex: Vec<String> = p.data().iter().map(|b| format!("{b:02x}")).collect();
                let _ = writeln!(out, "+{}: {}", start.elapsed().as_millis(), hex.join(" "));
            }
            let _ = out.flush();
        })
        .expect("virtual destination");
    eprintln!("listening on \"SPG Capture\" for {secs} s");
    // Optional: also listen to a source whose name contains the second argument.
    let _inport;
    if let Some(want) = std::env::args().nth(2) {
        let src = coremidi::Sources.into_iter().find(|s| s.display_name().unwrap_or_default().contains(&want));
        let port = client
            .input_port("capture-in", move |pl: &coremidi::PacketList| {
                for p in pl.iter() {
                    let hex: Vec<String> = p.data().iter().map(|b| format!("{b:02x}")).collect();
                    println!("src: {}", hex.join(" "));
                }
            })
            .expect("input port");
        match src {
            Some(s) => {
                eprintln!("also listening to source {}", s.display_name().unwrap_or_default());
                port.connect_source(&s).expect("connect");
            }
            None => eprintln!("no source matching {want}"),
        }
        _inport = Some(port);
    }
    // Raw CoreMIDI destination order (what DOSBox-X's midiconfig index means, 0-based).
    for (i, d) in coremidi::Destinations.into_iter().enumerate() {
        eprintln!("  dest {i:2}: {}", d.display_name().unwrap_or_default());
    }
    std::thread::sleep(Duration::from_secs(secs));
}

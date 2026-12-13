//! syx-bridge GO_FILE SEND.syx RECV.syx : test bridge for the Librarian with a software
//! synth (e.g. Dexed). Creates a virtual source "SPG Out" and destination "SPG In".
//! Sends SEND.syx on "SPG Out" once GO_FILE exists (so nothing is sent until the synth
//! is set up), and appends every SysEx arriving on "SPG In" to RECV.syx. Runs 30 minutes.

use std::io::Write;
use std::time::Duration;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (go, send, recv) = (a[1].clone(), a[2].clone(), a[3].clone());
    let client = coremidi::Client::new("syx-bridge").expect("client");
    let src = client.virtual_source("SPG Out").expect("source");
    let r2 = recv.clone();
    let _dst = client
        .virtual_destination("SPG In", move |pl: &coremidi::PacketList| {
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&r2).unwrap();
            for p in pl.iter() {
                let _ = f.write_all(p.data());
                eprintln!("received {} bytes", p.data().len());
            }
        })
        .expect("destination");
    eprintln!("\"SPG Out\" and \"SPG In\" are up; waiting for {go}");
    for _ in 0..1800 {
        if std::path::Path::new(&go).exists() {
            let data = std::fs::read(&send).expect("syx");
            // One packet per SysEx message.
            for m in data.split_inclusive(|&b| b == 0xF7) {
                let pkt = coremidi::PacketBuffer::new(0, m);
                src.received(&pkt).expect("send");
                std::thread::sleep(Duration::from_millis(50));
            }
            eprintln!("sent {} bytes", data.len());
            let _ = std::fs::remove_file(&go);
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

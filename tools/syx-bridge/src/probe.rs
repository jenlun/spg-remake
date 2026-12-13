//! lib-probe INSTMENT.LIB "INSTRUMENT" BLOCK CHANNEL "PORT NAME" OUT.syx [DEVICE_ID]
//! Receive test with a real instrument: sends ONLY the block's dump request(s) (read-only)
//! to the destination named PORT NAME, records all SysEx from the source of the same name
//! for a while, saves it and lists the program names the Librarian's upload code finds.
//! DEVICE_ID (hex) replaces the channel-derived device byte for Roland requests.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut lib = spg_io::instlib::parse(&std::fs::read(&a[1]).unwrap()).unwrap();
    lib.extend(spg_io::instlib::builtin());
    let inst = lib.iter().find(|i| i.name == a[2]).expect("instrument");
    let b = &inst.blocks[a[3].parse::<usize>().unwrap()];
    let ch: u8 = a[4].parse().unwrap();
    let port = &a[5];
    let dev = a.get(7).map(|s| u8::from_str_radix(s, 16).unwrap());
    let client = coremidi::Client::new("lib-probe").unwrap();
    let dest = coremidi::Destinations.into_iter().find(|d| d.display_name().as_deref() == Some(port.as_str())).expect("destination");
    let src = coremidi::Sources.into_iter().find(|d| d.display_name().as_deref() == Some(port.as_str())).expect("source");
    let got: Arc<Mutex<Vec<u8>>> = Arc::default();
    let g2 = got.clone();
    let last = Arc::new(Mutex::new(Instant::now()));
    let l2 = last.clone();
    let inp = client
        .input_port("probe-in", move |pl: &coremidi::PacketList| {
            for p in pl.iter() {
                let d = p.data();
                if d.iter().any(|&x| x == 0xF0 || x < 0x80 || x == 0xF7) {
                    g2.lock().unwrap().extend_from_slice(d);
                    *l2.lock().unwrap() = Instant::now();
                }
            }
        })
        .unwrap();
    inp.connect_source(&src).unwrap();
    let out = client.output_port("probe-out").unwrap();
    let reqs = b.requests(ch);
    println!("{} request(s) for {} / {} to \"{port}\", first: {:02x?}", reqs.len(), inst.name, b.name, reqs[0].0);
    let per_program = reqs.len() > 1;
    for (mut m, pause) in reqs {
        if let Some(d) = dev {
            if m.get(1) == Some(&0x41) {
                m[2] = d;
            }
        }
        let before = got.lock().unwrap().iter().filter(|&&x| x == 0xF7).count();
        out.send(&dest, &coremidi::PacketBuffer::new(0, &m)).unwrap();
        // One request at a time: wait for the reply (or 600 ms) before the next.
        let t = Instant::now();
        while per_program && t.elapsed() < Duration::from_millis(600) && got.lock().unwrap().iter().filter(|&&x| x == 0xF7).count() == before {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(pause.max(10)));
    }
    *last.lock().unwrap() = Instant::now();
    while last.lock().unwrap().elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let data = got.lock().unwrap().clone();
    std::fs::write(&a[6], &data).unwrap();
    let msgs: Vec<&[u8]> = data.split_inclusive(|&x| x == 0xF7).filter(|m| m.first() == Some(&0xF0)).collect();
    let mut up = spg_io::instlib::Upload::new(b, ch);
    if let Some(d) = dev {
        let _ = d;
    }
    let used = msgs.iter().filter(|m| up.feed(m)).count();
    println!("received {} bytes, {} SysEx message(s), {} used; {} of {} programs", data.len(), msgs.len(), used, up.received(), b.programs);
    for (i, p) in up.programs().iter().enumerate().take(b.programs) {
        print!("{:>3} {:<12}", i + 1, b.program_name(p));
        if i % 5 == 4 {
            println!();
        }
    }
    println!();
}

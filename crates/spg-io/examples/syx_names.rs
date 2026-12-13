//! syx_names INSTMENT.LIB "INSTRUMENT" FILE.syx : feed a SysEx file through the
//! Librarian's upload code (as Receive / bank Load do) and list the program names.

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let lib = spg_io::instlib::parse(&std::fs::read(&a[1]).unwrap()).unwrap();
    let inst = lib.iter().find(|i| i.name == a[2]).expect("instrument");
    let data = std::fs::read(&a[3]).unwrap();
    let msgs: Vec<&[u8]> = data.split_inclusive(|&b| b == 0xF7).filter(|m| m.first() == Some(&0xF0)).collect();
    for b in &inst.blocks {
        let mut up = spg_io::instlib::Upload::new(b, 1);
        let used = msgs.iter().filter(|m| up.feed(m)).count();
        println!("{}: {} message(s) used, {} of {} programs", b.name, used, up.received(), b.programs);
        for (i, p) in up.programs().iter().enumerate() {
            print!("{:>3} {:<12}", i + 1, b.program_name(p));
            if i % 4 == 3 {
                println!();
            }
        }
    }
}

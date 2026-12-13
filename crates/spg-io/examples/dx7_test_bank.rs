//! dx7_test_bank INSTMENT.LIB OUT.syx : a DX7 32-voice bank with voices named
//! "SPGTEST 01".."SPGTEST 32" (parameters zero), made by the Librarian's own code.

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let lib = spg_io::instlib::parse(&std::fs::read(&a[1]).unwrap()).unwrap();
    let dx = lib.iter().find(|i| i.name == "YAMAHA DX7/TX").unwrap();
    let b = &dx.blocks[0];
    let progs: Vec<Vec<u8>> = (0..32)
        .map(|n| {
            let mut v = vec![0u8; b.program_len()];
            b.set_program_name(&mut v, &format!("SPGTEST {:02}", n + 1));
            v
        })
        .collect();
    let (m, _) = b.transmit(1, &progs).remove(0);
    std::fs::write(&a[2], &m).unwrap();
    println!("{} bytes", m.len());
}

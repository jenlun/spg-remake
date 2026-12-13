//! sng-dump: print what the .SNG importer sees in a Sequencer Plus Gold song.
//! Usage: sng-dump FILE.SNG [--notes]

use spg_core::model::EventKind;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!("usage: sng-dump FILE.SNG [--notes]");
        std::process::exit(2);
    };
    let show_notes = args.iter().any(|a| a == "--notes");
    let s = spg_io::sng::import(&std::fs::read(path)?, 64)?;
    println!("tempo {} BPM, PPQ {}, default meter {}, tempo track {:?}", s.tempo, s.ppq, s.default_ts, s.tempo_track.map(|t| t + 1));
    for (i, t) in s.tracks.iter().enumerate().filter(|(_, t)| t.is_recorded()) {
        let evs = t.abs_events(s.ppq);
        let notes = evs.iter().filter(|(_, e)| e.kind.is_note()).count();
        println!(
            "track {:2} {:<20} port {} ch {:2} prg {:>3} loop {} mute {} bars {:4} notes {:5} other {} edit-mem {}",
            i + 1,
            t.name,
            t.port,
            t.channel,
            t.program.map(|p| p.to_string()).unwrap_or_else(|| ".".into()),
            t.looped,
            t.muted,
            t.measures.len(),
            notes,
            evs.len() - notes,
            s.track_mem_free(i)
        );
        if show_notes {
            for (tick, e) in &evs {
                match &e.kind {
                    EventKind::Note { pitch, vel, off_vel, dur } => println!("    {tick:7} note {pitch:3} vel {vel:3} off {off_vel:3} dur {dur}"),
                    k => println!("    {tick:7} {k:?}"),
                }
            }
        }
    }
    Ok(())
}

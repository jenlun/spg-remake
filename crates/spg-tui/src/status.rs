//! Status area shared by all sequencer screens (manual pp. 39–40).

use crate::app::App;
use crate::theme::f;
use crate::ui::{rpad, Painter};
use spg_engine::Transport;

pub fn mem_free(app: &App) -> i64 {
    // Edit screens show the free memory of the current track (manual p.71), except at
    // "Into Buffer?" (song memory, as in 4.11).
    let into = app.prompt.as_ref().is_some_and(|p| p.text == "Into Buffer?");
    if app.screen() == crate::app::ScreenId::Edit && !into {
        // The original updates it when the track or bar changes, not on every edit.
        let key = (app.cur_track, app.view.bar);
        if let Some((k, v)) = app.edit.mem_cache.get() {
            if k == key {
                return v;
            }
        }
        let v = app.song.track_mem_free(app.cur_track).max(0);
        app.edit.mem_cache.set(Some((key, v)));
        return v;
    }
    app.song.mem_free().max(0)
}

/// Position shown as bar:beat. While stopped SpG shows "bar:0" at a bar start.
pub fn bar_beat(app: &App) -> String {
    let st = app.engine.status.lock().clone();
    let running = st.transport != Transport::Stopped;
    let tick = if running { st.tick } else { app.position };
    let bb = app.song.bar_beat(tick, app.cur_track);
    if !running && bb.beat == 1 && bb.click == 0 {
        format!("{}:0", bb.bar)
    } else if tick < 0 {
        // Lead-in counts up toward 1:1 (manual p.40).
        format!("{}:{}", bb.bar - 1, bb.beat)
    } else {
        format!("{}:{}", bb.bar, bb.beat)
    }
}

pub fn draw(app: &App, p: &mut Painter) {
    let text = p.st(f::TEXT);
    let lab = p.st(f::LABELS);
    let status = app.engine.status.lock().clone();
    // H_Multi replaces the status area (original screen).
    if let Some(h) = &app.hmulti {
        let b = h.block(app.cur_track);
        p.put(2, 1, " ESC - Cancel Recording     MULTI                Spacebar - Start Recording", text);
        p.put(2, 2, &format!(" Record Tracks: {:>2} through {:>2}.", b[0] + 1, b[b.len() - 1] + 1), text);
        p.put(51, 2, &format!("Chan Assign Mode: {}", if h.fixed { "FIXED" } else { "FLOATING" }), text);
        return;
    }
    // Line 1 (columns as in SpG 4.11)
    p.put(2, 1, "Song", lab);
    let name = app.song.name.clone();
    p.put(7, 1, &name, text);
    if let Some(s) = app.song.solo {
        if app.blink_on() {
            let fl = p.st(f::FLASH);
            p.put(28, 1, &format!("SOLO {}", s + 1), fl);
        }
    }
    if app.play_range.on {
        if app.blink_on() {
            let fl = p.st(f::FLASH);
            p.put(37, 1, "RANGE ON", fl);
        }
        if app.play_range.looped {
            p.put(46, 1, "LOOP ACTIVE", text);
        }
    }
    let (word, flash) = match status.transport {
        Transport::Stopped if app.rec_armed || app.punch.armed => ("REC ", true),
        Transport::Stopped => ("STOP", false),
        Transport::Playing => ("PLAY", false),
        Transport::WaitingSync => ("WAIT", true),
        Transport::RecArmed => ("REC ", true),
        Transport::Recording => ("REC ", false),
    };
    if !flash || app.blink_on() {
        let sel = p.st(f::SEL_TEXT);
        p.put(59, 1, word, sel);
    }
    p.put(68, 1, "Mem", lab);
    p.put(72, 1, &mem_free(app).to_string(), text);
    // Line 2
    let t = &app.song.tracks[app.cur_track];
    p.put(2, 2, "Tk", lab);
    p.put(5, 2, &rpad(&(app.cur_track + 1).to_string(), 3), text);
    p.put(9, 2, &t.display_name(), text);
    p.put(30, 2, "BPM", lab);
    let bpm = if status.transport != Transport::Stopped { status.bpm.round() as u16 } else { app.song.tempo };
    p.put(34, 2, &bpm.to_string(), text);
    p.put(40, 2, "CK:", lab);
    p.put(43, 2, app.cfg.clock.label(), text);
    p.put(58, 2, &bar_beat(app), text);
    if app.cfg.engine.metronome.on {
        p.put(67, 2, "METRO", text);
    }
    if status.last_error.is_some() {
        let fl = p.st(f::FLASH);
        p.put(73, 2, "NOMIDI", fl);
    }
}

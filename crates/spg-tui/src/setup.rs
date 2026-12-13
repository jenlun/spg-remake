//! Setup screen (XSETUP from Main): the Universal Librarian's setup (see librarian.rs).

use crate::app::App;
use crate::ui::Painter;
use crossterm::event::KeyEvent;

pub fn draw(app: &App, p: &mut Painter) {
    crate::librarian::draw_setup(app, p)
}

pub fn key(app: &mut App, k: KeyEvent) {
    crate::librarian::setup_key(app, k)
}

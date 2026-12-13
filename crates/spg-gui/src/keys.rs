//! winit keys → the crossterm events the UI already handles, as a terminal would send them.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use winit::keyboard::{Key, ModifiersState, NamedKey};

pub fn mods(m: ModifiersState) -> KeyModifiers {
    let mut k = KeyModifiers::NONE;
    if m.shift_key() {
        k |= KeyModifiers::SHIFT;
    }
    if m.control_key() {
        k |= KeyModifiers::CONTROL;
    }
    if m.alt_key() {
        k |= KeyModifiers::ALT;
    }
    k
}

/// `logical` is the key as typed (shift applied); `plain` the key without modifiers
/// (Option+I on a Mac types "ˆ", but SPG wants Alt-I).
pub fn map(logical: &Key, plain: &Key, m: ModifiersState) -> Option<KeyEvent> {
    let km = mods(m);
    let code = match logical {
        Key::Named(n) => match n {
            NamedKey::F1 => KeyCode::F(1),
            NamedKey::F2 => KeyCode::F(2),
            NamedKey::F3 => KeyCode::F(3),
            NamedKey::F4 => KeyCode::F(4),
            NamedKey::F5 => KeyCode::F(5),
            NamedKey::F6 => KeyCode::F(6),
            NamedKey::F7 => KeyCode::F(7),
            NamedKey::F8 => KeyCode::F(8),
            NamedKey::F9 => KeyCode::F(9),
            NamedKey::F10 => KeyCode::F(10),
            NamedKey::F11 => KeyCode::F(11),
            NamedKey::F12 => KeyCode::F(12),
            NamedKey::ArrowUp => KeyCode::Up,
            NamedKey::ArrowDown => KeyCode::Down,
            NamedKey::ArrowLeft => KeyCode::Left,
            NamedKey::ArrowRight => KeyCode::Right,
            NamedKey::Home => KeyCode::Home,
            NamedKey::End => KeyCode::End,
            NamedKey::PageUp => KeyCode::PageUp,
            NamedKey::PageDown => KeyCode::PageDown,
            // The Help key on Mac extended keyboards sits where Ins is.
            NamedKey::Insert | NamedKey::Help => KeyCode::Insert,
            NamedKey::Delete => KeyCode::Delete,
            NamedKey::Escape => KeyCode::Esc,
            NamedKey::Enter => KeyCode::Enter,
            NamedKey::Tab if m.shift_key() => KeyCode::BackTab,
            NamedKey::Tab => KeyCode::Tab,
            NamedKey::Backspace => KeyCode::Backspace,
            NamedKey::Space => KeyCode::Char(' '),
            _ => return None,
        },
        Key::Character(s) => {
            let typed = s.chars().next()?;
            let c = if m.alt_key() || m.control_key() {
                // The key's own letter, not the Option character.
                let base = match plain {
                    Key::Character(p) => p.chars().next().unwrap_or(typed),
                    _ => typed,
                };
                if m.control_key() {
                    base.to_ascii_lowercase()
                } else if m.shift_key() {
                    base.to_ascii_uppercase()
                } else {
                    base
                }
            } else {
                typed
            };
            // A terminal reports Shift only for letters.
            let km = if !c.is_ascii_alphabetic() && !m.alt_key() && !m.control_key() { km - KeyModifiers::SHIFT } else { km };
            return Some(KeyEvent::new(KeyCode::Char(c), km));
        }
        _ => return None,
    };
    Some(KeyEvent::new(code, km))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(s: &str) -> Key {
        Key::Character(s.into())
    }

    #[test]
    fn keys_as_a_terminal_sends_them() {
        let none = ModifiersState::empty();
        assert_eq!(map(&ch("a"), &ch("a"), none), Some(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE)));
        assert_eq!(map(&ch("A"), &ch("a"), ModifiersState::SHIFT), Some(KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT)));
        assert_eq!(map(&ch("+"), &ch("="), ModifiersState::SHIFT), Some(KeyEvent::new(KeyCode::Char('+'), KeyModifiers::NONE)));
        // Option-I types "ˆ" on macOS; SPG gets Alt-I.
        assert_eq!(map(&ch("ˆ"), &ch("i"), ModifiersState::ALT), Some(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::ALT)));
        assert_eq!(map(&ch("n"), &ch("n"), ModifiersState::CONTROL), Some(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL)));
        assert_eq!(map(&Key::Named(NamedKey::F2), &Key::Named(NamedKey::F2), ModifiersState::SHIFT), Some(KeyEvent::new(KeyCode::F(2), KeyModifiers::SHIFT)));
        assert_eq!(map(&Key::Named(NamedKey::Tab), &Key::Named(NamedKey::Tab), ModifiersState::SHIFT).unwrap().code, KeyCode::BackTab);
    }
}

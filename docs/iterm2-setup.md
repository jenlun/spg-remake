# Running SPG in iTerm2

SpG uses a lot of function keys, Shift+function keys, Alt keys and Ctrl+cursor keys. Make these changes once so they reach the program.

1. **iTerm2 → Settings → Profiles → Keys → General**
   - *Left Option key* (and the right one if you like): set to **Esc+**. The Alt-I/M/S/T clock-source keys need this.
   - *Report keys using CSI u*: turn it **on**. SPG then gets unambiguous Esc, Shift+F-keys and Ctrl+arrows.
2. **macOS System Settings → Keyboard → Keyboard Shortcuts → Function Keys**
   - Turn on **"Use F1, F2, etc. keys as standard function keys"**. If you leave it off, hold `fn` with every F-key.
3. **macOS System Settings → Keyboard → Keyboard Shortcuts → Mission Control**
   - Turn off *Move left a space* / *Move right a space* (Ctrl+←/→). SpG uses those keys to move 8 bars in View and 4 units in Edit.
   - Also turn off the Mission Control F-key bindings (F3 / Ctrl-F3 and so on) if they are set.
4. **Window size**: at least **80×25**. A taller window shows more tracks and pitches, like SpG's 43/50-line modes.
5. **Font**: any monospaced font with box-drawing characters. Menlo, SF Mono and "Perfect DOS VGA 437" all work well.

## Mac keyboard equivalents
| SpG key | Mac laptop |
|---|---|
| Home / End | fn+← / fn+→ |
| PgUp / PgDn | fn+↑ / fn+↓ |
| Ins | Not on Mac keyboards. **Ctrl-N** does the same (View, Tempo window, Edit screens), or use an external keyboard |
| Del (forward delete) | fn+Backspace |

## Mouse
SPG uses the mouse as SpG did:
- Click a menu word to run that command, or click a row or field to put the cursor there.
- Double-click goes deeper (Main → View → Edit). In Edit, double-clicking inserts a note on an empty spot or deletes the note under the pointer.
- Drag a note in Edit to move it. Right-drag changes its length.
- The right button works as [Esc], and the wheel scrolls.

While the mouse is in use, hold **Option** to select text in iTerm2. Start with `spg /nm` to turn the mouse off.

## Menu help
Press `/` or `?` to highlight a menu command and see what it does. Then:
- a letter or ←/→ moves the highlight;
- [Enter] runs the command;
- [Esc] leaves help.

The help texts come from `BASHELP.SEQ` in your original SpG installation. The folder that holds it is set with Config [F4] → Help (default `~/.config/spg`).

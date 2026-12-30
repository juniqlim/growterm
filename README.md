<p align="center">
  <img src="assets/banner.svg" alt="growTerm banner" width="100%"/>
</p>

[한국어](README.ko.md)

A terminal app that grows — GPU-accelerated terminal emulator written in Rust for macOS. With a few fun features.

## Design Goals

- **Modular**: Each module has a single responsibility. You don't need to know the VT parser to fix clipboard copy.
- **Testable**: Pure functions and state machines are verified with unit tests; module interactions with integration tests.
- **Evolvable**: Reversible structure makes it safe to change, grow, and evolve.

## Features

- **GPU Rendering** — wgpu-based 2-pass rendering (background + glyphs)
- **Tabs** — Cmd+T/W to open/close, Cmd+1-9 to switch, Cmd+Shift+[/] to cycle, click tab bar, hover a tab and click × to close, new tabs inherit working directory
- **VT Parsing** — SGR attributes (bold, dim, italic, underline, strikethrough, inverse), 256/RGB color, cursor movement, screen clearing
- **TUI App Support** — Alternate screen, scroll regions, mouse tracking (SGR), bracketed paste, synchronized output, cursor visibility (DECTCEM)
- **Scrollback** — 10,000 line history, Cmd+PageUp/PageDown, draggable auto-hiding scrollbar
- **Session restore** — reopening the app brings back the windows and tabs that were open, each tab with its directory and past output (programs are not resumed). Output is kept in `~/.config/growterm/session.toml`, readable only by you; `restore_history = false` turns that off
- **Copy Mode** — Vim-style copy mode (Cmd+Shift+C) with hjkl navigation
- **Mouse Selection & Clipboard** — Drag selection with wide character awareness, Cmd+C/V, Cmd+A to copy input line
- **URL Highlight** — Cmd+hover to underline and detect URLs
- **Pomodoro Timer** — Configurable work/break cycle with input blocking (default 25min/3min), resettable from the menu
- **Response Timer** — Per-tab command response time measurement
- **Coaching** — AI coaching layer with word wrapping (uses Claude CLI)
- **Font Zoom** — Cmd+=/- to adjust size (8pt–72pt)
- **Box Drawing** — Light, heavy, double, and rounded corner characters with geometric rendering
- **Keyboard** — xterm-style encoding, Shift/Ctrl/Alt modifier combinations, kitty keyboard protocol

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| Cmd+N | New window |
| Cmd+T | New tab |
| Cmd+W | Close tab |
| Cmd+1–9 | Switch to tab by number |
| Cmd+Option+1–9 | Switch to window by number (shown in the title when there are several) |
| Cmd+Shift+[ / ] | Previous / next tab |
| Cmd+Shift+D | Split tabs into windows: 2 side by side, 3–4 in quarters (tabs past the 4th stay with the 1st) |
| Cmd+Shift+M | Gather every window's tabs into this one, back at its size before the split |
| Cmd+C | Copy |
| Cmd+V | Paste |
| Cmd+A | Copy input line to clipboard |
| Cmd+= / Cmd+- | Zoom in / out |
| Cmd+PageUp/Down | Scroll one page |
| Cmd+Home / End | Scroll to top / bottom |
| Cmd+Click | Open URL under cursor |
| Shift+Drag | Select text while a program is using the mouse |
| `` ` `` or Cmd+Shift+C | Enter / exit copy mode |
| Cmd+P | Toggle pomodoro timer |
| Cmd+R | Toggle response timer |
| Cmd+Shift+R | Reload config |

AI Coaching, Transparent Mode, and Reset Pomodoro have no key of their own — use
the View menu, or give them one. All of these can be changed: see [Shortcuts](#shortcuts-macos).

### On Linux

GNOME and X11 claim the Super key, so the shortcuts sit on Ctrl and Alt instead.
There is no menu bar here either — the toggles and Reset Pomodoro live in the
dock icon's right-click menu.

| Shortcut | Action |
|---|---|
| Ctrl+C | Copy selection |
| Ctrl+V | Paste |
| Ctrl+A | Copy input line to clipboard |
| Shift+Drag | Select text while a program is using the mouse |
| Ctrl+Shift+N | New window |
| Ctrl+Shift+T | New tab |
| Ctrl+Shift+W | Close tab |
| Ctrl+Shift+M | Gather every window's tabs into this one |
| Ctrl+Shift+F | Search |
| Alt+1–9 | Switch to tab by number |
| Alt+[ / Alt+] | Previous / next tab |
| Ctrl+= / Ctrl+- | Zoom in / out |
| Ctrl+Shift+PageUp/Down | Scroll one page |
| Ctrl+Shift+Home / End | Scroll to top / bottom |
| Ctrl+Shift+P | Toggle pomodoro timer |
| Ctrl+Shift+R | Toggle response timer |
| Ctrl+Shift+K | Toggle AI coaching |
| Ctrl+Shift+O | Toggle transparent mode |
| Ctrl+Shift+L | Reload config |

**Ctrl+C copies only when something is selected.** With an empty selection it
stays SIGINT, so a runaway program can still be stopped. Ctrl+V and Ctrl+A have
no such tell, so they shadow the shell's literal-next and start-of-line keys —
Ctrl+Shift+C/V/A do the same jobs if you would rather leave those alone.

Copy mode is entered with `` ` ``. Cmd+Shift+C has no Linux counterpart, since
Ctrl+Shift+C is copy here.

### Copy Mode

| Key | Action |
|---|---|
| j / k | Move 1 line down / up |
| h / l | Move 10 lines up / down |
| v | Toggle visual mode (multi-line selection) |
| Cmd+C | Copy selection and exit copy mode |

## Configuration

Settings are stored in `~/.config/growterm/config.toml`. All fields are optional — omitted values use defaults.

```toml
font_family = "FiraCodeNerdFontMono-Retina"  # font name
font_size = 32.0                              # font size in pt
pomodoro = false                              # enable pomodoro timer
pomodoro_work_seconds = 1500                  # work duration in seconds
pomodoro_break_seconds = 180                  # break duration in seconds
response_timer = false                        # enable response timer
restore_history = true                        # bring back past output after a restart
coaching = true                               # enable AI coaching
coaching_command = "claude -p ..."            # custom coaching command
transparent_tab_bar = false                   # transparent tab/title bar
header_opacity = 0.8                          # tab bar opacity (0.0–1.0)
unfocused_tint = 0.25                         # grey an unfocused window (0.0 = off)
window_width = 800                            # initial window width
window_height = 600                           # initial window height
window_x = 100                                # window x position
window_y = 50                                 # window y position

[copy_mode_keys]
down = "j"                                    # single key or array
up = "k"
visual = "v"
half_page_down = ["h", "d"]
half_page_up = ["l", "u"]
yank = "y"
open_url = "o"
exit = ["q", "Escape", "`"]
```

Legacy individual config files (`pomodoro_enabled`, etc.) are automatically migrated to `config.toml` on first load.

### Shortcuts (macOS)

Write only the shortcuts you want to change; these are the defaults. Press
Cmd+Shift+R afterwards — every window, the tab labels, and the View menu follow.

```toml
[shortcuts]
new_window = "cmd+n"
detach_tab = "cmd+shift+n"
split_tabs = "cmd+shift+d"
gather_tabs = "cmd+shift+m"
new_tab = "cmd+t"
close_tab = "cmd+w"
next_window = "cmd+`"
prev_window = "cmd+shift+`"
next_tab = "cmd+shift+]"
prev_tab = "cmd+shift+["
select_tab = "cmd"                            # held with 1–9
select_window = "cmd+option"                  # held with 1–9
page_up = "cmd+pageup"
page_down = "cmd+pagedown"
scroll_to_top = "cmd+home"
scroll_to_bottom = "cmd+end"
copy_input_line = "cmd+a"
copy_mode = "cmd+shift+c"
copy = "cmd+c"
paste = "cmd+v"
search = "cmd+f"
zoom_in = "cmd+="
zoom_out = "cmd+-"
pomodoro = "cmd+p"
reset_pomodoro = ""                           # no shortcut
response_timer = "cmd+r"
coaching = ""
transparent_mode = ""
reload_config = "cmd+shift+r"
```

- Modifiers are `cmd`, `shift`, `ctrl` and `option`. Every shortcut needs `cmd`; keys without it belong to the shell.
- Keys are letters, digits, symbols, or `escape`, `return`, `tab`, `space`, `backspace`, `delete`, `up`, `down`, `left`, `right`, `home`, `end`, `pageup`, `pagedown`, `f1`–`f12`. 1–9 are kept for `select_tab` and `select_window`.
- `""` turns a shortcut off.
- An entry that cannot be used keeps its default, and the window title says why.
- Keys macOS takes for itself, such as Cmd+Shift+3/4/5 (screenshots), never reach growTerm. Cmd+Q always quits.

The Linux shortcuts are fixed.

### Coaching

When a pomodoro break starts, growTerm captures all terminal output from the work session and sends it to an AI for coaching feedback. The response is displayed as an overlay during the break.

**Default behavior** — Uses Claude CLI (`claude -p`) with this system prompt:

> You are a coach. Don't judge or teach. Briefly describe what you observed, and ask a question about something the user might have missed. Answer in Korean, 3–4 sentences max.

**Using a different model** — Set `coaching_command` to any shell command. The terminal output is piped to stdin.

```toml
# Example: use GPT-4o instead
coaching_command = "openai api chat.completions.create -m gpt-4o"

# Example: use a local Ollama model
coaching_command = "ollama run llama3"

# Example: use Claude with a custom prompt
coaching_command = "claude --system-prompt 'You are a concise code reviewer.' -p"
```

## Architecture

```
Key Input → Input Encoding → PTY
                              ↓
                           VT Parser
                              ↓
                             Grid
                              ↓
                        Render Commands
                              ↓
                         GPU Rendering → Screen
```

### Shared Types
Data types shared by all modules (`Cell`, `Color`, `KeyEvent`, etc.). A common language so modules can talk to each other.

### Input Encoding
Translates keystrokes into bytes the shell understands.

`Ctrl+C → \x03` · `Arrow Up → \x1b[A`

### PTY
PTY (Pseudo-Terminal) is a pipe between our app and the shell. Fools the shell into thinking it's connected to a real terminal.

`\x03 → shell → \x1b[31mHello`

### VT Parser
Parses the raw bytes from the shell into structured commands.

`\x1b[31mHi → [SetColor(Red), Print('H'), Print('i')]`

### Grid
A 2D grid of cells, like a spreadsheet. Stores each character with its position and style. Also keeps scrollback history.

`[SetColor(Red), Print('H')] → grid[row=0][col=0] = 'H' (red)`

### Render Commands
Reads the grid and produces a draw list. Adds cursor, selection highlight, and IME overlay on top.

`grid[0][0]='H'(red) → DrawCell { row:0, col:0, char:'H', fg:#FF0000, bg:#000000 }`

### GPU Rendering
Takes the draw list and paints pixels on screen using the GPU. Each character becomes a bitmap composited onto the window.

`DrawCell { char:'H', fg:#FF0000 } → pixels on screen`

### macOS
Creates the window, receives mouse/keyboard events from the OS, and handles IME (Korean input).

### App
The conductor. Connects all modules: keystrokes come in, shell output comes back, the grid updates, the screen redraws.

## Build & Run

```bash
cargo build --release
cargo run -p growterm-app
```

### Install as macOS App

```bash
./install.sh
```

Builds the release binary and installs `growTerm.app` to `/Applications`.

## Test

```bash
cargo test
```

717+ tests (unit + integration).

### Install on Ubuntu UI

Linux support uses `winit` with `wgpu`'s Vulkan/OpenGL backends.

```bash
./install-ubuntu.sh
growterm
```

For a normal Ubuntu package:

```bash
./package-ubuntu-deb.sh
sudo apt install ./target/packages/growterm_0.1.0_$(dpkg --print-architecture).deb
```

See [docs/ubuntu.md](docs/ubuntu.md) for details and GNOME notes.

## Requirements

- Rust (stable)
- macOS (wgpu Metal backend)
- Ubuntu/Linux UI (experimental, wgpu Vulkan/OpenGL backend)

## License

MIT

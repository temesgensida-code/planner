# planner

A local, monochrome terminal project planner built with Rust and ratatui.

- Per-project tasks, milestones, countdowns, notes and a free-form plan
- Priorities and due dates (`2026-12-25` or `+3d`)
- Countdowns play a sound and show a full-screen alert when time is up
- Runs only while open, no background process
- Data lives in one local JSON file: `~/.local/share/planner/data.json`
- Arrow keys only, no vim bindings. Press `?` for every shortcut.

## Install

Install directly from GitHub (requires Rust/Cargo):

```sh
curl -fsSL https://raw.githubusercontent.com/temesgensida-code/planner/main/install.sh | bash
```

Then run `planner` from anywhere in your terminal.

## Run from source

    cargo run --release

Countdown example: press `3`, then `n`, then type `Deep work @ 25m`.
Sound uses `canberra-gtk-play`, `paplay`, `pw-play` or `mpv` if present, otherwise the terminal bell.

If your Rust is older than 1.85 and cargo complains about `unicode-segmentation`, run:

    cargo update unicode-segmentation --precise 1.11.0

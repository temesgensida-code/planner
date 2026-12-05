use std::io::Write;
use std::process::{Command, Stdio};

/// Plays an alert. Tries common system players, then falls back to the terminal bell.
pub fn alert() {
    let candidates: [(&str, &[&str]); 5] = [
        ("canberra-gtk-play", &["-i", "complete"]),
        ("paplay", &["/usr/share/sounds/freedesktop/stereo/complete.oga"]),
        ("pw-play", &["/usr/share/sounds/freedesktop/stereo/complete.oga"]),
        ("afplay", &["/System/Library/Sounds/Glass.aiff"]),
        ("mpv", &["--no-video", "--really-quiet", "/usr/share/sounds/freedesktop/stereo/complete.oga"]),
    ];
    for (cmd, args) in candidates {
        if Command::new(cmd)
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            return;
        }
    }
    let mut out = std::io::stdout();
    let _ = out.write_all(b"\x07\x07\x07");
    let _ = out.flush();
}

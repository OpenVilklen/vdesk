# vdesk apps 0.2
vkit (shared library), vterm (terminal), vfiles (files), vedit (editor),
vmon (system monitor), vview (images), vshot (screenshot), vlock (lock screen).

Build deps (Debian/Ubuntu): libgtk-3-dev libvte-2.91-dev libpam0g-dev, plus Rust.
    cargo build --release            # binaries in target/release/
    sudo ./install.sh                # installs to /usr/local/bin

Shortcuts
- vterm: Ctrl+Shift+T/W tabs, Ctrl+Shift+C/V copy/paste, Ctrl+Shift+P preferences, Ctrl +/-/0 zoom
- vfiles: F2 rename, Delete trash, Ctrl+C/X/V, Backspace up
- vedit: Ctrl+N/O/S, Ctrl+Shift+S save as, Ctrl+Z / Ctrl+Y
- vview: arrows, + - 0
- vshot --now: capture immediately

vlock warning: if it crashes or is killed, the screen is unlocked. Keep i3lock
until you have tried vlock on your own machine.

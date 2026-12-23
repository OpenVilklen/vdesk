# vdesk 0.2
Lightweight desktop: Rust + GTK3 on X11, openbox as the window manager.

## Install (Ubuntu 24.04+, x86_64; prebuilt binary included)
    sudo ./install.sh
Then log out and pick the "vdesk" session.

## Use
- `vdesk settings`  settings (or right-click the desktop)
- Super: menu | Ctrl+Alt+L: lock | Ctrl+Alt+T: terminal | volume keys
- Config: ~/.config/vdesk/config.toml (changes apply immediately)

## What's inside
Panels, application menu, window list, workspaces, system tray (XEmbed),
network, volume, battery, clock, notifications, screen lock (i3lock + xss-lock),
one theme for openbox window frames and GTK apps. UI is English unless the
system language is Arabic.

## Note
The theme writes your GTK settings files. Existing ones are copied once to
`<file>.before-vdesk`. Turn it off with "Theme apps and windows".

## Not included
Wayland, a window manager of our own, StatusNotifier-only tray icons.

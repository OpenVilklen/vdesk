# vdesk 0.4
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

## New in 0.4
- Own apps (source in apps/): vterm, vfiles, vedit, vmon, vview, vshot, vlock
- Settings home page with sections and search; Windows, Shortcuts and Profiles pages
- Lock stays on i3lock. To try vlock, set the lock command to `vlock` in Session.
  If vlock crashes or is killed the screen is unlocked.
- Profiles never change the session commands.
- Upgrading: your old favorites are kept; add vfiles/vedit/vterm from the Menu page And Branding.

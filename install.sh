#!/bin/sh
set -e
cd "$(dirname "$0")"
if command -v apt-get >/dev/null; then
    apt-get update
    apt-get install -y libgtk-3-0t64 libvte-2.91-0 libpam0g wmctrl openbox papirus-icon-theme picom xsettingsd i3lock xss-lock \
        x11-xserver-utils libnotify-bin pulseaudio-utils policykit-1-gnome network-manager dbus
fi
bin=bin/vdesk
[ -x "$bin" ] || { cargo build --release; bin=target/release/vdesk; }
install -Dm755 "$bin" /usr/local/bin/vdesk
install -Dm755 session/vdesk-session /usr/local/bin/vdesk-session
install -Dm644 session/vdesk.desktop /usr/share/xsessions/vdesk.desktop
[ -x bin/vterm ] || (cd apps && cargo build --release)
sh apps/install.sh
echo "Done. Log out and choose the vdesk session."

#!/bin/sh
set -e
cd "$(dirname "$0")"
if [ -z "${VDESK_NO_APT:-}" ] && command -v apt-get >/dev/null; then
    apt-get update
    apt-get install -y libgtk-3-0t64 libvte-2.91-0 libpam0g wmctrl openbox papirus-icon-theme picom xsettingsd i3lock xss-lock \
        x11-xserver-utils libnotify-bin pulseaudio-utils lxpolkit network-manager dbus
fi
bin=bin/vdesk
[ -x "$bin" ] || { cargo build --release; bin=target/release/vdesk; }
install -Dm755 "$bin" /usr/local/bin/vdesk
install -Dm755 session/vdesk-session /usr/local/bin/vdesk-session
install -Dm644 session/vdesk.desktop /usr/share/xsessions/vdesk.desktop
[ -x bin/vterm ] || (cd apps && cargo build --release)
sh apps/install.sh
# Vilklen branding. fastfetch is not in every release, so it is optional.
[ -z "${VDESK_NO_APT:-}" ] && command -v apt-get >/dev/null && { apt-get install -y fastfetch || echo "fastfetch is not available, skipping"; }
install -Dm644 branding/vilklen-logo.svg /usr/share/icons/hicolor/scalable/apps/vilklen.svg
install -Dm644 branding/vilklen.txt /usr/share/vilklen/vilklen.txt
[ -e /etc/xdg/fastfetch/config.jsonc ] || install -Dm644 branding/fastfetch.jsonc /etc/xdg/fastfetch/config.jsonc
if command -v fastfetch >/dev/null && ! command -v neofetch >/dev/null; then
    ln -s "$(command -v fastfetch)" /usr/local/bin/neofetch
fi
echo "Done. Log out and choose the vdesk session."

#!/bin/sh
# Run after `cargo build --release`.
set -eu
cd "$(dirname "$0")"
for app in vterm vfiles vedit vmon vview vshot vlock vstore vinstall; do
    src="../bin/$app"; [ -x "$src" ] || src="target/release/$app"
    install -Dm755 "$src" "/usr/local/bin/$app"
    case $app in vlock) continue ;; esac
    mkdir -p /usr/local/share/applications
    printf '[Desktop Entry]\nType=Application\nName=%s\nName[ar]=%s\nExec=%s\nIcon=%s\nCategories=%s\n' \
        "$(case $app in vterm) echo Terminal;; vfiles) echo Files;; vedit) echo Editor;; vmon) echo 'System Monitor';; vview) echo Images;; vshot) echo Screenshot;; vstore) echo Software;; vinstall) echo "Install system";; esac)" \
        "$(case $app in vterm) echo 'الطرفية';; vfiles) echo 'الملفات';; vedit) echo 'المحرر';; vmon) echo 'مراقب النظام';; vview) echo 'الصور';; vshot) echo 'لقطة الشاشة';;  vstore) echo 'المتجر';; vinstall) echo 'تثبيت النظام';; esac)" \
        "$(case $app in vterm) echo 'vterm';; vfiles) echo 'vfiles %f';; vedit) echo 'vedit %f';; vview) echo 'vview %f';; *) echo $app;; esac)" \
        "$(case $app in vterm) echo utilities-terminal;; vfiles) echo system-file-manager;; vedit) echo accessories-text-editor;; vmon) echo utilities-system-monitor;; vview) echo image-x-generic;; vshot) echo applets-screenshooter;; vstore|vinstall) echo system-software-install;; esac)" \
        "$(case $app in vterm) echo 'System;TerminalEmulator;';; vfiles) echo 'System;FileManager;';; vedit) echo 'Utility;TextEditor;';; vmon) echo 'System;Monitor;';; vview) echo 'Graphics;Viewer;';; vshot) echo 'Utility;';; vstore|vinstall) echo 'System;';; esac)" \
        > "/usr/local/share/applications/$app.desktop"
done
install -Dm644 vlock/vlock.pam /etc/pam.d/vlock
install -Dm755 vinstall/backend.sh /usr/local/libexec/vinstall-backend

#!/bin/sh
# Install the running vdesk live system on a whole disk. Run as root.
# Usage: vinstall-backend DISK USER HOSTNAME   (password on standard input)
set -eu
export LC_ALL=C PATH=/usr/sbin:/usr/bin:/sbin:/bin
disk=$1 user=$2 host=$3
image=/run/live/medium/live/filesystem.squashfs
target=/mnt/vinstall
die() { echo "ERROR: $*" >&2; exit 1; }

[ "$(id -u)" = 0 ] || die "must run as root"
[ -b "$disk" ] && [ "$(lsblk -dno TYPE "$disk")" = disk ] || die "not a whole disk: $disk"
printf '%s' "$user" | grep -Eqx '[a-z][a-z0-9_-]{0,30}' || die "bad user name"
[ "$user" != root ] || die "bad user name"
printf '%s' "$host" | grep -Eqx '[A-Za-z0-9][A-Za-z0-9-]{0,62}' || die "bad computer name"
IFS= read -r password || true
[ -n "$password" ] || die "empty password"
[ -f "$image" ] || die "not running from the live medium"
# Refuse a disk that is in use in any way (this also protects the live medium).
[ -z "$(lsblk -nro MOUNTPOINT "$disk" | tr -d '[:space:]')" ] || die "$disk is in use"
live=$(findmnt -no SOURCE /run/live/medium)
case $live in "$disk"*) die "$disk is the live medium" ;; esac
size=$(lsblk -bdno SIZE "$disk")
[ "$size" -ge 10000000000 ] || die "disk is smaller than 10 GB"
if [ -d /sys/firmware/efi ]; then grubdir=/usr/lib/grub/x86_64-efi; else grubdir=/usr/lib/grub/i386-pc; fi
[ -d "$grubdir" ] || die "GRUB files for this boot mode are missing"
for c in parted mkfs.ext4 mkfs.vfat unsquashfs grub-install wipefs; do
    command -v $c >/dev/null || die "missing tool: $c"
done

cleanup() { umount -R "$target" 2>/dev/null || true; }
trap cleanup EXIT

echo "== Partitioning $disk"
wipefs -a "$disk"
parted -s "$disk" mklabel gpt \
    mkpart bios 1MiB 3MiB set 1 bios_grub on \
    mkpart esp fat32 3MiB 515MiB set 2 esp on \
    mkpart root ext4 515MiB 100%
udevadm settle
esp=$(lsblk -lnpo NAME "$disk" | sed -n 3p)
root=$(lsblk -lnpo NAME "$disk" | sed -n 4p)
[ -b "$esp" ] && [ -b "$root" ] || die "partitions not found"
mkfs.vfat -F32 "$esp"
mkfs.ext4 -F "$root"

echo "== Copying the system"
mkdir -p "$target"
mount "$root" "$target"
unsquashfs -f -n -d "$target" "$image"
mkdir -p "$target/boot/efi"
mount "$esp" "$target/boot/efi"

echo "== Configuring"
printf 'UUID=%s / ext4 errors=remount-ro 0 1\nUUID=%s /boot/efi vfat umask=0077 0 1\n' \
    "$(blkid -s UUID -o value "$root")" "$(blkid -s UUID -o value "$esp")" > "$target/etc/fstab"
echo "$host" > "$target/etc/hostname"
printf '127.0.0.1 localhost\n127.0.1.1 %s\n' "$host" > "$target/etc/hosts"
: > "$target/etc/machine-id"
for d in dev dev/pts proc sys run; do mount --bind "/$d" "$target/$d"; done
chroot "$target" useradd -m -s /bin/bash -G sudo "$user"
printf '%s:%s\n' "$user" "$password" | chroot "$target" chpasswd
chroot "$target" env DEBIAN_FRONTEND=noninteractive apt-get purge -y 'live-boot*' 'live-config*'
rm -f "$target/usr/local/bin/vinstall" "$target/usr/local/share/applications/vinstall.desktop" \
    "$target/usr/local/libexec/vinstall-backend"
# The kernel lives on the live medium in some images, so copy it if missing.
ls "$target"/boot/vmlinuz-* >/dev/null 2>&1 || cp "/lib/modules/$(uname -r)/vmlinuz" "$target/boot/vmlinuz-$(uname -r)"
mode=-c
[ -e "$target/boot/initrd.img-$(uname -r)" ] && mode=-u
chroot "$target" update-initramfs $mode -k "$(uname -r)"

echo "== Installing the boot loader"
if [ -d /sys/firmware/efi ]; then
    chroot "$target" grub-install --target=x86_64-efi --efi-directory=/boot/efi --removable
else
    chroot "$target" grub-install --target=i386-pc "$disk"
fi
chroot "$target" update-grub
sync
echo "== Done. Restart and remove the USB drive."

#!/usr/bin/env bash
set -euo pipefail

if [[ $EUID -ne 0 ]]; then
    echo "Please run as root: sudo $0"
    exit 1
fi

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
DIST_DIR="$SCRIPT_DIR/dist"
TSKKZX_K="$DIST_DIR/tskkZX.k"
TSKKZX_M="$DIST_DIR/tskkZX.m"
TSKKZX_EFI="$DIST_DIR/tskkZX.efi"

if [[ ! -f "$TSKKZX_M" || ! -f "$TSKKZX_EFI" ]]; then
    echo "Error: tskkZX build files not found. Run ./build.sh first."
    exit 1
fi

echo "=================================================="
echo "  tskkZX Installer (ZETA EXTREME / BIOS & UEFI)"
echo "=================================================="
echo ""
echo "Available drives:"
lsblk -dpno NAME,SIZE,MODEL,TRAN | nl -w2 -s') '
echo ""

mapfile -t DRIVES < <(lsblk -dpno NAME)
if [[ ${#DRIVES[@]} -eq 0 ]]; then
    echo "No drives found."
    exit 1
fi

read -rp "Select drive number to install tskkZX to [1-${#DRIVES[@]}]: " CHOICE
if ! [[ "$CHOICE" =~ ^[0-9]+$ ]] || (( CHOICE < 1 || CHOICE > ${#DRIVES[@]} )); then
    echo "Invalid selection."
    exit 1
fi

DRIVE="${DRIVES[$((CHOICE - 1))]}"
echo "Selected drive: $DRIVE"

ESP_PART="$(lsblk -rno NAME,PARTTYPE,FSTYPE "$DRIVE" | awk 'tolower($2)=="c12a7328-f81f-11d2-ba4b-00a0c93ec93b" || ($3=="vfat" && $2=="0xef") {print "/dev/"$1; exit}')"
if [[ -z "$ESP_PART" ]]; then
    ESP_PART="$(lsblk -rno NAME,FSTYPE,MOUNTPOINT "$DRIVE" | awk '$2=="vfat" && ($3=="/boot/efi" || $3=="/efi" || $3=="/boot") {print "/dev/"$1; exit}')"
fi

ROOT_PART="$(lsblk -rno NAME,FSTYPE,MOUNTPOINT "$DRIVE" | awk '$3=="/" {print "/dev/"$1; exit}')"
if [[ -z "$ROOT_PART" ]]; then
    ROOT_PART="$(lsblk -rno NAME,FSTYPE "$DRIVE" | awk '$2 ~ /^(ext4|btrfs|xfs|f2fs)$/ {print "/dev/"$1; exit}')"
fi

MNT_ESP=""
MNT_ROOT=""
cleanup() {
    if [[ -n "$MNT_ESP" ]] && mountpoint -q "$MNT_ESP"; then umount "$MNT_ESP" || true; rmdir "$MNT_ESP" || true; fi
    if [[ -n "$MNT_ROOT" ]] && mountpoint -q "$MNT_ROOT"; then umount "$MNT_ROOT" || true; rmdir "$MNT_ROOT" || true; fi
}
trap cleanup EXIT

if [[ -n "$ESP_PART" ]]; then
    ESP_DIR="$(lsblk -rno MOUNTPOINT "$ESP_PART" | head -n1)"
    if [[ -z "$ESP_DIR" ]]; then
        MNT_ESP="$(mktemp -d /tmp/tskkzx-esp.XXXXXX)"
        mount "$ESP_PART" "$MNT_ESP"
        ESP_DIR="$MNT_ESP"
    fi

    mkdir -p "$ESP_DIR/EFI/tskkZX"
    cp "$TSKKZX_EFI" "$ESP_DIR/EFI/tskkZX/tskkZX.efi"
    echo "[UEFI] Installed $ESP_DIR/EFI/tskkZX/tskkZX.efi"

    TARGET_EFI=""
    for cand in \
        "/EFI/systemd/systemd-bootx64.efi" \
        "/EFI/pika/grubx64.efi" \
        "/EFI/kali/grubx64.efi" \
        "/EFI/ubuntu/grubx64.efi" \
        "/EFI/debian/grubx64.efi" \
        "/EFI/fedora/grubx64.efi" \
        "/EFI/arch/grubx64.efi" \
        "/EFI/refind/refind_x64.efi" \
        "/EFI/Microsoft/Boot/bootmgfw.efi"; do
        if [[ -f "$ESP_DIR$cand" ]]; then
            TARGET_EFI="${cand//\//\\}"
            break
        fi
    done
    if [[ -z "$TARGET_EFI" ]]; then
        FOUND_EFI="$(find "$ESP_DIR/EFI" -maxdepth 2 \( -iname "systemd-boot*.efi" -o -iname "grub*.efi" \) ! -path "*/tskk*" 2>/dev/null | head -n1 || true)"
        if [[ -n "$FOUND_EFI" ]]; then
            REL_EFI="${FOUND_EFI#$ESP_DIR}"
            TARGET_EFI="${REL_EFI//\//\\}"
        fi
    fi
    if [[ -n "$TARGET_EFI" ]]; then
        echo "$TARGET_EFI" > "$ESP_DIR/EFI/tskkZX/target.cfg"
        echo "[UEFI] Configured target.cfg -> $TARGET_EFI"
    fi

    if [[ -d "$ESP_DIR/loader/entries" ]]; then
        cat > "$ESP_DIR/loader/entries/tskkZX.conf" << 'EOF'
title tskkZX (ZETA EXTREME Boot)
efi /EFI/tskkZX/tskkZX.efi
EOF
        echo "[UEFI] Added systemd-boot entry: $ESP_DIR/loader/entries/tskkZX.conf"
    fi

    if [[ -d /sys/firmware/efi ]] && command -v efibootmgr >/dev/null 2>&1; then
        PART_NUM="$(lsblk -no PARTN "$ESP_PART" | tr -d ' ')"
        if [[ -n "$PART_NUM" ]]; then
            efibootmgr -B -L "tskkZX" >/dev/null 2>&1 || true
            efibootmgr -c -d "$DRIVE" -p "$PART_NUM" -L "tskkZX" -l '\EFI\tskkZX\tskkZX.efi' >/dev/null 2>&1 && \
                echo "[UEFI] Added 'tskkZX' to UEFI firmware boot menu (efibootmgr)" || true
        fi
    fi
fi

if [[ -n "$ROOT_PART" ]]; then
    ROOT_DIR="$(lsblk -rno MOUNTPOINT "$ROOT_PART" | head -n1)"
    if [[ -z "$ROOT_DIR" ]]; then
        MNT_ROOT="$(mktemp -d /tmp/tskkzx-root.XXXXXX)"
        mount "$ROOT_PART" "$MNT_ROOT"
        ROOT_DIR="$MNT_ROOT"
        if [[ ! -d "$ROOT_DIR/etc" && -d "$ROOT_DIR/@/etc" ]]; then
            ROOT_DIR="$ROOT_DIR/@"
        elif [[ ! -d "$ROOT_DIR/etc" && -d "$ROOT_DIR/root/etc" ]]; then
            ROOT_DIR="$ROOT_DIR/root"
        fi
    fi

    ROOT_PREFIX="${ROOT_DIR%/}"
    mkdir -p "$ROOT_PREFIX/boot"
    if [[ -f "$TSKKZX_K" ]]; then
        cp "$TSKKZX_K" "$ROOT_PREFIX/boot/tskkZX.k"
    fi
    cp "$TSKKZX_M" "$ROOT_PREFIX/boot/tskkZX.m"
    echo "[OS] Installed $ROOT_PREFIX/boot/tskkZX.m"

    if [[ -d "$ROOT_PREFIX/etc/systemd/system" ]]; then
        python3 - "$TSKKZX_M" "$ROOT_PREFIX/usr/local/bin/tskkZXd" << 'PYEOF' 2>/dev/null || true
import struct, sys
with open(sys.argv[1], "rb") as f:
    data = f.read()
if data[:8] == b"TSKKMGR\0":
    rb_len, kt_len = struct.unpack("<II", data[8:16])
    daemon = data[16 + rb_len : 16 + rb_len + kt_len]
    with open(sys.argv[2], "wb") as out:
        out.write(daemon)
PYEOF
        if [[ -f "$ROOT_PREFIX/usr/local/bin/tskkZXd" ]]; then
            chmod 755 "$ROOT_PREFIX/usr/local/bin/tskkZXd"
            cat > "$ROOT_PREFIX/etc/systemd/system/tskkZX.service" << 'EOF'
[Unit]
Description=tskkZX ZETA EXTREME Performance Daemon
After=multi-user.target

[Service]
Type=simple
ExecStart=/usr/local/bin/tskkZXd
Restart=always

[Install]
WantedBy=multi-user.target
EOF
            mkdir -p "$ROOT_PREFIX/etc/systemd/system/multi-user.target.wants"
            ln -sf /etc/systemd/system/tskkZX.service "$ROOT_PREFIX/etc/systemd/system/multi-user.target.wants/tskkZX.service"
            echo "[OS] Installed & enabled tskkZX.service (tskkZXd)"
        fi
    fi

    if [[ -f "$DIST_DIR/libtskkzx.so" ]]; then
        mkdir -p "$ROOT_PREFIX/usr/local/lib" "$ROOT_PREFIX/usr/local/bin"
        cp "$DIST_DIR/libtskkzx.so" "$ROOT_PREFIX/usr/local/lib/libtskkzx.so"
        chmod 755 "$ROOT_PREFIX/usr/local/lib/libtskkzx.so"
        cat > "$ROOT_PREFIX/usr/local/bin/tskkzx-run" << 'EOF'
#!/usr/bin/env bash
export LD_PRELOAD="/usr/local/lib/libtskkzx.so${LD_PRELOAD:+:$LD_PRELOAD}"
exec "$@"
EOF
        chmod 755 "$ROOT_PREFIX/usr/local/bin/tskkzx-run"
        echo "[Payload] Installed $ROOT_PREFIX/usr/local/lib/libtskkzx.so and tskkzx-run"
    fi

    if [[ -f "$DIST_DIR/tskkzx_bpf.o" ]]; then
        mkdir -p "$ROOT_PREFIX/usr/local/lib"
        cp "$DIST_DIR/tskkzx_bpf.o" "$ROOT_PREFIX/usr/local/lib/tskkzx_bpf.o"
        echo "[eBPF] Installed $ROOT_PREFIX/usr/local/lib/tskkzx_bpf.o"
        if [[ "$ROOT_DIR" == "/" ]] && command -v bpftool >/dev/null 2>&1 && [[ -d /sys/fs/bpf ]]; then
            rm -rf /sys/fs/bpf/tskkzx
            mkdir -p /sys/fs/bpf/tskkzx
            if bpftool prog loadall /usr/local/lib/tskkzx_bpf.o /sys/fs/bpf/tskkzx >/dev/null 2>&1; then
                bpftool cgroup attach /sys/fs/cgroup sock_ops pinned /sys/fs/bpf/tskkzx/tskkzx_sockops >/dev/null 2>&1 || true
                echo "[eBPF] Loaded & attached tskkzx_bpf.o (sockops TCP_NODELAY/QUICKACK + sched trace)"
            fi
        fi
    fi

    if [[ -f "$SCRIPT_DIR/.tskkm-update" ]]; then
        mkdir -p "$ROOT_PREFIX/etc/tskkZX"
        cp "$SCRIPT_DIR/.tskkm-update" "$ROOT_PREFIX/etc/tskkZX/.tskkm-update"
    fi

    # Build & install Ring-0 all-core SMP kernel module if kernel headers are present
    KVER="$(uname -r)"
    if [[ "$ROOT_DIR" == "/" && -d "$SCRIPT_DIR/kmod" && -d "/lib/modules/$KVER/build" ]] && command -v make >/dev/null 2>&1; then
        TMP_KMOD="$(mktemp -d /tmp/tskkzx-kmod.XXXXXX)"
        cp "$SCRIPT_DIR/kmod/"* "$TMP_KMOD/"
        if make -C "$TMP_KMOD" KDIR="/lib/modules/$KVER/build" >/dev/null 2>&1; then
            mkdir -p "/lib/modules/$KVER/extra" /etc/modules-load.d
            : > /etc/modules-load.d/tskkzx.conf
            for mod in tskkzx_ring0 tskkzx_qos tskkzx_gpu_bar tskkzx_hotplug tskkzx_pcie_fabric; do
                if [[ -f "$TMP_KMOD/${mod}.ko" ]]; then
                    cp "$TMP_KMOD/${mod}.ko" "/lib/modules/$KVER/extra/${mod}.ko"
                    echo "$mod" >> /etc/modules-load.d/tskkzx.conf
                fi
            done
            depmod -a "$KVER" >/dev/null 2>&1 || true
            for mod in tskkzx_ring0 tskkzx_qos tskkzx_gpu_bar tskkzx_hotplug tskkzx_pcie_fabric; do
                modprobe "$mod" >/dev/null 2>&1 || true
            done
            echo "[Ring-0] Built & loaded all 5 tskkzx kernel modules"
        fi
        rm -rf "$TMP_KMOD"
    fi

    if [[ -d "$ROOT_PREFIX/etc/grub.d" ]]; then
        ROOT_UUID="$(blkid -s UUID -o value "$ROOT_PART" || true)"
        VMLINUZ_REL="$(ls "$ROOT_PREFIX"/boot/vmlinuz* 2>/dev/null | head -n1 | sed "s|^$ROOT_PREFIX||" || true)"
        INITRD_REL="$(ls "$ROOT_PREFIX"/boot/initrd.img* "$ROOT_PREFIX"/boot/initramfs-*.img "$ROOT_PREFIX"/boot/booster.img* 2>/dev/null | head -n1 | sed "s|^$ROOT_PREFIX||" || true)"

        cat > "$ROOT_PREFIX/etc/grub.d/40_tskkZX" << EOF
#!/bin/sh
exec tail -n +3 \$0
menuentry "tskkZX (ZETA EXTREME Boot)" {
    if [ "\$grub_platform" = "efi" ]; then
        search --no-floppy --file --set=root /EFI/tskkZX/tskkZX.efi
        chainloader /EFI/tskkZX/tskkZX.efi
    else
        search --no-floppy --file --set=root /boot/tskkZX.k
        multiboot2 /boot/tskkZX.k
        module2 /boot/tskkZX.m
        ${VMLINUZ_REL:+module2 $VMLINUZ_REL root=UUID=$ROOT_UUID ro quiet}
        ${INITRD_REL:+module2 $INITRD_REL}
        boot
    fi
}
EOF
        chmod +x "$ROOT_PREFIX/etc/grub.d/40_tskkZX"
        echo "[OS] Added GRUB entry: $ROOT_PREFIX/etc/grub.d/40_tskkZX"

        if [[ "$ROOT_DIR" == "/" ]]; then
            if [[ -d /boot/grub ]] && command -v update-grub >/dev/null 2>&1; then
                update-grub
            elif [[ -d /boot/grub ]] && command -v grub-mkconfig >/dev/null 2>&1; then
                grub-mkconfig -o /boot/grub/grub.cfg
            elif [[ -d /boot/grub2 ]] && command -v grub2-mkconfig >/dev/null 2>&1; then
                grub2-mkconfig -o /boot/grub2/grub.cfg
            fi
        fi
    fi
fi

echo ""
echo "Done! 'tskkZX (ZETA EXTREME Boot)' has been installed on $DRIVE."

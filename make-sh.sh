#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

if [[ ! -f dist/tskkZX.k || ! -f dist/tskkZX.efi || ! -f dist/tskkZX.m ]]; then
    ./build.sh
fi

OUT="dist/tskkZX-install.sh"
TMP_TAR="/tmp/tskkzx-bundle.tar.gz"
tar -czf "$TMP_TAR" -C . dist/tskkZX.k dist/tskkZX.m dist/tskkZX.efi dist/libtskkzx.so dist/tskkzx_bpf.o install.sh .tskkm-update kmod/tskkzx_ring0.c kmod/tskkzx_qos.c kmod/tskkzx_gpu_bar.c kmod/tskkzx_hotplug.c kmod/tskkzx_pcie_fabric.c kmod/Makefile

cat > "$OUT" << 'EOF'
#!/usr/bin/env bash
set -euo pipefail
if [[ $EUID -ne 0 ]]; then
    echo "Please run as root: sudo bash $0"
    exit 1
fi
TMP_DIR="$(mktemp -d /tmp/tskkzx-pkg.XXXXXX)"
trap 'rm -rf "$TMP_DIR"' EXIT
ARCHIVE_LINE="$(awk '/^__ARCHIVE_BELOW__$/ {print NR + 1; exit 0}' "$0")"
tail -n +"$ARCHIVE_LINE" "$0" | base64 -d | tar -xz -C "$TMP_DIR"
bash "$TMP_DIR/install.sh"
exit 0
__ARCHIVE_BELOW__
EOF

base64 "$TMP_TAR" >> "$OUT"
rm -f "$TMP_TAR"
chmod +x "$OUT"
ls -lh "$OUT"

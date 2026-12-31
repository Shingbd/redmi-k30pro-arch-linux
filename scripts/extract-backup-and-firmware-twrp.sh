#!/usr/bin/env bash
set -euo pipefail

# Read-only TWRP backup and firmware extractor for Redmi K30 Pro / POCO F2 Pro (lmi).
# Runs on your HOST computer (Mac/Linux) with the phone booted into TWRP recovery
# and USB debugging (adb) enabled.
#
# It does NOT modify any partition on the phone. All extracted files are written
# to <output_dir> on the host machine (default: ./device-backup).
#
# Usage:
#   ./scripts/extract-backup-and-firmware-twrp.sh [output_dir]

OUT_DIR=${1:-"./device-backup"}
mkdir -p "$OUT_DIR/firmware"

command -v adb >/dev/null 2>&1 || {
  echo "error: adb not found in PATH" >&2
  exit 1
}

echo "=== Checking TWRP adb connection ==="
adb get-state >/dev/null
adb shell 'test -d /dev/block/bootdevice/by-name || test -d /dev/block/by-name' || {
  echo "error: device does not look like TWRP recovery (missing by-name block dir)" >&2
  exit 1
}

BY_NAME=$(adb shell 'if [ -d /dev/block/bootdevice/by-name ]; then echo /dev/block/bootdevice/by-name; else echo /dev/block/by-name; fi' | tr -d '\r')
echo "Using partition directory: $BY_NAME"

dump_part() {
  local part="$1"
  local out="$OUT_DIR/stock-${part}.img"
  echo "=== Dumping $part -> $out (read-only) ==="
  adb exec-out "dd if=$BY_NAME/$part bs=4096 2>/dev/null" > "$out"
  ls -lh "$out"
}

for p in boot dtbo recovery vbmeta; do
  if adb shell "[ -e $BY_NAME/$p ]" | tr -d '\r'; then
    dump_part "$p" || echo "warn: failed to dump $p"
  else
    echo "skip: partition $p not found"
  fi
done

echo "=== Dumping exact device memory/reg from live DT ==="
adb shell 'if [ -r /sys/firmware/devicetree/base/memory/reg ]; then base64 /sys/firmware/devicetree/base/memory/reg; fi' \
  | tr -d '\r' | base64 -d > "$OUT_DIR/memory-reg.bin" 2>/dev/null || true
if [ -s "$OUT_DIR/memory-reg.bin" ]; then
  python3 - "$OUT_DIR/memory-reg.bin" <<'PY'
import struct, sys
from pathlib import Path
b = Path(sys.argv[1]).read_bytes()
total = 0
print("memory@80000000 reg entries:")
for i in range(0, len(b), 16):
    if i + 16 > len(b): break
    ah, al, sh, sl = struct.unpack_from(">4I", b, i)
    addr = (ah << 32) | al
    size = (sh << 32) | sl
    total += size
    print(f"  <0x{ah:x} 0x{al:x} 0x{sh:x} 0x{sl:x}>  # 0x{addr:09x} + 0x{size:x} ({size/1024**3:.4f} GiB)")
print(f"Total RAM: 0x{total:x} ({total/1024**3:.4f} GiB)")
PY
fi

pull_ro_partition() {
  local part="$1"
  local mnt="/tmp/ro_${part}"
  local sub="$2"
  local dst="$OUT_DIR/firmware/$3"
  echo "=== Extracting $part:$sub -> $dst ==="
  mkdir -p "$dst"
  adb shell "
    set -e
    mkdir -p $mnt
    umount $mnt 2>/dev/null || true
    mount -o ro $BY_NAME/$part $mnt
    trap 'umount $mnt 2>/dev/null || true; rmdir $mnt 2>/dev/null || true' EXIT
    tar -C $mnt -cf - $sub
  " | tar -C "$dst" -xf - || echo "warn: could not extract $part:$sub"
}

pull_ro_partition modem image modem
pull_ro_partition vendor firmware vendor_firmware
pull_ro_partition bluetooth image bt
pull_ro_partition dsp . dsp

echo "=== Summary ==="
du -sh "$OUT_DIR" "$OUT_DIR/firmware"/* 2>/dev/null || true
echo "DONE: keep $OUT_DIR private (contains proprietary firmware and device backups)."

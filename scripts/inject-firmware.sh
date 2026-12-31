#!/usr/bin/env bash
set -euo pipefail

# Inject extracted Xiaomi lmi (SM8250) firmware blobs into a rootfs directory,
# tarball (.tar/.tar.gz), or ext4 image (.img/.ext4).
#
# Usage:
#   ./scripts/inject-firmware.sh <firmware_dir> [target]
#
# <firmware_dir> can be ./device-backup/firmware (containing modem/image,
# vendor_firmware/firmware, bt/image, dsp) or any flat/structured directory.
# [target] defaults to ./artifacts/arch-lmi-rootfs-ready.tar.gz.

ROOT_DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
FW_DIR=${1:-}
TARGET=${2:-"$ROOT_DIR/artifacts/arch-lmi-rootfs-ready.tar.gz"}

if [ -z "$FW_DIR" ] || [ ! -d "$FW_DIR" ]; then
  cat >&2 <<'EOF'
usage: inject-firmware.sh <firmware_dir> [target_dir_or_tarball_or_ext4]
Example:
  ./scripts/inject-firmware.sh ./device-backup/firmware /mnt/linuxroot
  ./scripts/inject-firmware.sh ./device-backup/firmware ./artifacts/arch-lmi-rootfs-ready.tar.gz
EOF
  exit 2
fi

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
OUT_FW="$STAGE/lib/firmware"
mkdir -p "$OUT_FW"

MODEM_IMG="$FW_DIR/modem/image"
VENDOR_FW="$FW_DIR/vendor_firmware/firmware"
BT_IMG="$FW_DIR/bt/image"
DSP_DIR="$FW_DIR/dsp"

# Also allow passing a flat directory directly
[ -d "$MODEM_IMG" ] || MODEM_IMG="$FW_DIR"
[ -d "$VENDOR_FW" ] || VENDOR_FW="$FW_DIR"
[ -d "$BT_IMG" ] || BT_IMG="$FW_DIR"

squash_mdt() {
  local mdt="$1"
  local out="$2"
  [ -f "$mdt" ] || return 1
  python3 - "$mdt" "$out" <<'PY'
import struct
import sys
from pathlib import Path

mdt_path = Path(sys.argv[1])
out_path = Path(sys.argv[2])
base = mdt_path.with_suffix('')
mdt = mdt_path.read_bytes()

# Parse ELF32/ELF64 header (Qualcomm MDT files are ELF32 or ELF64 little-endian)
if mdt[:4] != b'\x7fELF':
    raise SystemExit(f'not an ELF MDT file: {mdt_path}')

ei_class = mdt[4]
ei_data = mdt[5]
if ei_data != 1:
    raise SystemExit(f'unexpected endianness in {mdt_path}: {ei_data}')

if ei_class == 1:
    e_phoff, = struct.unpack_from('<I', mdt, 28)
    e_phentsize, e_phnum = struct.unpack_from('<HH', mdt, 42)
    def read_phdr(idx):
        off = e_phoff + idx * e_phentsize
        p_type, p_offset, p_vaddr, p_paddr, p_filesz, p_memsz, p_flags, p_align = struct.unpack_from('<8I', mdt, off)
        return p_type, p_offset, p_filesz, p_flags
elif ei_class == 2:
    e_phoff, = struct.unpack_from('<Q', mdt, 32)
    e_phentsize, e_phnum = struct.unpack_from('<HH', mdt, 54)
    def read_phdr(idx):
        off = e_phoff + idx * e_phentsize
        p_type, p_flags, p_offset, p_vaddr, p_paddr, p_filesz, p_memsz, p_align = struct.unpack_from('<II6Q', mdt, off)
        return p_type, p_offset, p_filesz, p_flags
else:
    raise SystemExit(f'unsupported ELF class in {mdt_path}: {ei_class}')

max_end = len(mdt)
segments = []
for i in range(e_phnum):
    p_type, p_offset, p_filesz, p_flags = read_phdr(i)
    if p_filesz == 0:
        continue
    seg_path = Path(f'{base}.b{i:02d}')
    if seg_path.is_file():
        data = seg_path.read_bytes()
        end = p_offset + len(data)
        if end > max_end:
            max_end = end
        segments.append((i, p_offset, data))

# Build unified image (pil-squasher style)
buf = bytearray(max_end)
buf[:len(mdt)] = mdt
for i, p_offset, data in segments:
    buf[p_offset:p_offset + len(data)] = data

out_path.parent.mkdir(parents=True, exist_ok=True)
out_path.write_bytes(buf)
print(f'squashed {mdt_path.name} ({len(segments)} segs) -> {out_path} ({len(buf)} bytes)')
PY
}

copy_glob() {
  local src_dir="$1"
  local pattern="$2"
  local dst_dir="$3"
  local count=0
  [ -d "$src_dir" ] || return 0
  mkdir -p "$dst_dir"
  shopt -s nullglob
  for f in "$src_dir"/$pattern; do
    [ -f "$f" ] || continue
    install -m 0644 "$f" "$dst_dir/$(basename "$f")"
    count=$((count + 1))
  done
  shopt -u nullglob
  if [ "$count" -gt 0 ]; then
    echo "copied $count files ($pattern) -> ${dst_dir#$STAGE}"
  fi
}

# 1. ADSP (DTS: firmware-name = "qcom/sm8250/adsp.mbn")
copy_glob "$MODEM_IMG" 'adsp.*' "$OUT_FW/qcom/sm8250"
copy_glob "$MODEM_IMG" 'adsp*.jsn' "$OUT_FW/qcom/sm8250"
if [ -f "$MODEM_IMG/adsp.mdt" ]; then
  squash_mdt "$MODEM_IMG/adsp.mdt" "$OUT_FW/qcom/sm8250/adsp.mbn"
  mkdir -p "$OUT_FW/qcom/sm8250/xiaomi/lmi"
  install -m 0644 "$OUT_FW/qcom/sm8250/adsp.mbn" "$OUT_FW/qcom/sm8250/xiaomi/lmi/adsp.mbn"
  copy_glob "$MODEM_IMG" 'adsp*.jsn' "$OUT_FW/qcom/sm8250/xiaomi/lmi"
fi

# 2. CDSP & SLPI (optional DSP remoteprocs)
copy_glob "$MODEM_IMG" 'cdsp.*' "$OUT_FW/qcom/sm8250"
copy_glob "$MODEM_IMG" 'cdspr.jsn' "$OUT_FW/qcom/sm8250"
if [ -f "$MODEM_IMG/cdsp.mdt" ]; then
  squash_mdt "$MODEM_IMG/cdsp.mdt" "$OUT_FW/qcom/sm8250/cdsp.mbn"
fi
copy_glob "$MODEM_IMG" 'slpi.*' "$OUT_FW/qcom/sm8250"
copy_glob "$MODEM_IMG" 'slpi*.jsn' "$OUT_FW/qcom/sm8250"
if [ -f "$MODEM_IMG/slpi.mdt" ]; then
  squash_mdt "$MODEM_IMG/slpi.mdt" "$OUT_FW/qcom/sm8250/slpi.mbn"
fi

# 3. Venus video codec (DTS: firmware-name = "qcom/sm8250/xiaomi/lmi/venus.mbn")
copy_glob "$MODEM_IMG" 'venus.*' "$OUT_FW/qcom/sm8250/xiaomi/lmi"
if [ -f "$MODEM_IMG/venus.mdt" ]; then
  squash_mdt "$MODEM_IMG/venus.mdt" "$OUT_FW/qcom/sm8250/xiaomi/lmi/venus.mbn"
fi

# 4. Adreno A650 GPU (device-signed zap shader + GMU/SQE if supplied)
# NOTE: On mainline Linux 7.1, replace a650_sqe.fw with upstream linux-firmware (>= v95 / 0x112)
# while KEEPING your device-signed a650_zap.{mdt,b00,b01,b02,elf}!
copy_glob "$VENDOR_FW" 'a650_zap.*' "$OUT_FW/qcom/sm8250/xiaomi/lmi"
copy_glob "$VENDOR_FW" 'a650_gmu.bin' "$OUT_FW/qcom"
copy_glob "$VENDOR_FW" 'a650_sqe.fw' "$OUT_FW/qcom"
copy_glob "$VENDOR_FW" 'a650_gmu.bin' "$OUT_FW/qcom/sm8250/xiaomi/lmi"
copy_glob "$VENDOR_FW" 'a650_sqe.fw' "$OUT_FW/qcom/sm8250/xiaomi/lmi"

# 5. IPA firmware
copy_glob "$VENDOR_FW" 'ipa_fws.*' "$OUT_FW/qcom/sm8250"
copy_glob "$VENDOR_FW" 'ipa_fws.*' "$OUT_FW/qcom/sm8250/xiaomi/lmi"

# 6. QCA6390 Wi-Fi (ath11k_pci)
QCA_SRC=""
if [ -d "$MODEM_IMG/qca6390" ]; then
  QCA_SRC="$MODEM_IMG/qca6390"
elif [ -d "$FW_DIR/qca6390" ]; then
  QCA_SRC="$FW_DIR/qca6390"
fi
if [ -n "$QCA_SRC" ]; then
  ATH_DST="$OUT_FW/ath11k/QCA6390/hw2.0"
  mkdir -p "$ATH_DST"
  for f in amss20.bin m3.bin Data.msc bdwlan.elf bd_j11.elf bd_j11_b.elf bd_j11gl.elf bd_j11in.elf regdb.bin regdb_j11.bin; do
    if [ -f "$QCA_SRC/$f" ]; then
      install -m 0644 "$QCA_SRC/$f" "$ATH_DST/$f"
    fi
  done
  copy_glob "$QCA_SRC" 'bdwlan.e*' "$ATH_DST"
  if [ -f "$ATH_DST/amss20.bin" ] && [ ! -e "$ATH_DST/amss.bin" ]; then
    install -m 0644 "$ATH_DST/amss20.bin" "$ATH_DST/amss.bin"
  fi
  if [ -f "$ATH_DST/bdwlan.elf" ] && [ ! -e "$ATH_DST/board.bin" ]; then
    install -m 0644 "$ATH_DST/bdwlan.elf" "$ATH_DST/board.bin"
  fi
  echo "installed ath11k QCA6390/hw2.0 firmware -> /lib/firmware/ath11k/QCA6390/hw2.0"
fi

# 7. QCA6390 Bluetooth (btqca + initramfs stage_runtime_firmware)
mkdir -p "$OUT_FW/qca"
for f in htbtfw20.tlv htnv20.bin htbtfw10.tlv htnv10.bin; do
  if [ -f "$BT_IMG/$f" ]; then
    install -m 0644 "$BT_IMG/$f" "$OUT_FW/qca/$f"
  fi
done
echo "installed QCA6390 Bluetooth firmware -> /lib/firmware/qca"

# 8. Speaker amp calibration (TFA9874) & WLAN MAC reference
copy_glob "$VENDOR_FW" 'tfa98xx.cnt' "$OUT_FW"
copy_glob "$VENDOR_FW" 'mono.cnt' "$OUT_FW"
if [ -f "$VENDOR_FW/wlan/qca_cld/qca6390/wlan_mac.bin" ]; then
  mkdir -p "$OUT_FW/wlan/qca_cld/qca6390"
  install -m 0644 "$VENDOR_FW/wlan/qca_cld/qca6390/wlan_mac.bin" "$OUT_FW/wlan/qca_cld/qca6390/wlan_mac.bin"
fi

# 9. DSP userspace skeletons (optional fastrpc)
if [ -d "$DSP_DIR" ]; then
  for sub in adsp cdsp sdsp; do
    if [ -d "$DSP_DIR/$sub" ]; then
      mkdir -p "$OUT_FW/qcom/sm8250/xiaomi/lmi/dsp/$sub"
      cp -a "$DSP_DIR/$sub/." "$OUT_FW/qcom/sm8250/xiaomi/lmi/dsp/$sub/"
    fi
  done
  echo "installed DSP skeletons -> /lib/firmware/qcom/sm8250/xiaomi/lmi/dsp"
fi

echo "=== Staged firmware summary ==="
du -sh "$OUT_FW"
(cd "$OUT_FW" && find . -type f | LC_ALL=C sort | head -n 40)

if [ -d "$TARGET" ]; then
  echo "=== Injecting into directory: $TARGET ==="
  mkdir -p "$TARGET/lib/firmware"
  cp -a "$OUT_FW/." "$TARGET/lib/firmware/"
  echo "DONE: firmware injected into directory $TARGET"
elif [[ "$TARGET" == *.tar.gz || "$TARGET" == *.tgz ]]; then
  echo "=== Injecting into tarball: $TARGET ==="
  [ -f "$TARGET" ] || { printf 'target tarball not found: %s\n' "$TARGET" >&2; exit 1; }
  WORK=$(mktemp -d)
  trap 'rm -rf "$STAGE" "$WORK"' EXIT
  if [ "$(id -u)" -eq 0 ]; then
    tar --numeric-owner -xpf "$TARGET" -C "$WORK"
    mkdir -p "$WORK/lib/firmware"
    cp -a "$OUT_FW/." "$WORK/lib/firmware/"
    tar --numeric-owner -czpf "$TARGET.new" -C "$WORK" .
    mv "$TARGET.new" "$TARGET"
  elif command -v fakeroot >/dev/null 2>&1; then
    fakeroot -- sh -c '
      set -e
      tar --numeric-owner -xpf "$1" -C "$2"
      mkdir -p "$2/lib/firmware"
      cp -a "$3/." "$2/lib/firmware/"
      tar --numeric-owner -czpf "$1.new" -C "$2" .
      mv "$1.new" "$1"
    ' sh "$TARGET" "$WORK" "$OUT_FW"
  else
    printf 'need root or fakeroot to repack tarball while preserving ownership\n' >&2
    exit 1
  fi
  echo "DONE: firmware injected into tarball $TARGET"
elif [[ "$TARGET" == *.img || "$TARGET" == *.ext4 ]]; then
  echo "=== Injecting into ext4 image: $TARGET ==="
  [ -f "$TARGET" ] || { printf 'target image not found: %s\n' "$TARGET" >&2; exit 1; }
  if [ "$(id -u)" -ne 0 ]; then
    exec sudo -E "$0" "$FW_DIR" "$TARGET"
  fi
  MNT=$(mktemp -d)
  trap 'umount "$MNT" 2>/dev/null || true; rm -rf "$STAGE" "$MNT"' EXIT
  mount -o loop,rw "$TARGET" "$MNT"
  mkdir -p "$MNT/lib/firmware"
  cp -a "$OUT_FW/." "$MNT/lib/firmware/"
  sync
  umount "$MNT"
  e2fsck -fy "$TARGET"
  echo "DONE: firmware injected into ext4 image $TARGET"
else
  printf 'unsupported target type (expected dir, .tar.gz, or .img/.ext4): %s\n' "$TARGET" >&2
  exit 2
fi

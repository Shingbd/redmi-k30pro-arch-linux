#!/usr/bin/env bash
set -euo pipefail

# Pack a standard Android boot header v2 direct-boot image (NO copydown shim)
# for Xiaomi Redmi K30 Pro / POCO F2 Pro (lmi) on HyperOS 3 bootloader.
#
# IMPORTANT: Flash the resulting image to the `recovery` partition, NOT `boot`!
# HyperOS 3 bootloader rejects custom mainline images in `boot` but boots them
# cleanly from `recovery` (`reboot recovery` or Volume Up + Power).
#
# Usage:
#   ./scripts/pack-boot-direct.sh <Image.gz> <sm8250-xiaomi-lmi.dtb> <initramfs.cpio.gz> [output.img]

IMAGE_GZ=${1:-}
DTB=${2:-}
RAMDISK=${3:-}
OUTPUT=${4:-"./boot-mainline-direct.img"}

if [ -z "$IMAGE_GZ" ] || [ -z "$DTB" ] || [ -z "$RAMDISK" ]; then
  cat >&2 <<'EOF'
usage: pack-boot-direct.sh <Image.gz> <sm8250-xiaomi-lmi.dtb> <initramfs.cpio.gz> [output.img]
Example:
  ./scripts/pack-boot-direct.sh Image-slim-full-clean.gz sm8250-xiaomi-lmi-6gb.dtb initramfs-sm8250-xiaomi-lmi.cpio.gz boot-mainline-direct.img
EOF
  exit 2
fi

for f in "$IMAGE_GZ" "$DTB" "$RAMDISK"; do
  [ -f "$f" ] || { echo "missing input file: $f" >&2; exit 1; }
done

MKBOOTIMG=${MKBOOTIMG:-}
if [ -z "$MKBOOTIMG" ]; then
  for c in "$(command -v mkbootimg 2>/dev/null || true)" "$(command -v mkbootimg.py 2>/dev/null || true)"; do
    if [ -n "$c" ] && [ -x "$c" ]; then MKBOOTIMG="$c"; break; fi
  done
fi
[ -n "$MKBOOTIMG" ] || {
  echo "mkbootimg not found; install android-tools-mkbootimg / mkbootimg or set MKBOOTIMG=/path/to/mkbootimg" >&2
  exit 1
}

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

# Append DTB to Image.gz (standard ARM64 direct boot format)
cat "$IMAGE_GZ" "$DTB" > "$WORK/kernel-with-dtb"

CMDLINE=${CMDLINE:-"clk_ignore_unused pd_ignore_unused fw_devlink=off pstore.backend=ramoops androidboot.hardware=qcom earlycon=msm_geni_serial,0xa90000 console=ttyGS0,115200 console=tty0 consoleblank=0 loglevel=4 kpti=off loop.max_part=7 lpm_levels.sleep_disabled=1 reboot=panic_warm swiotlb=2048 cgroup.memory=nokmem,nosocket msm_rtb.filter=0x237 service_locator.enable=1 drm_client_lib.active=fbdev fbcon=font:TER16x32"}

"$MKBOOTIMG" \
  --header_version 2 \
  --pagesize 4096 \
  --base 0x0 \
  --kernel_offset 0x8000 \
  --ramdisk_offset 0x01000000 \
  --tags_offset 0x100 \
  --dtb_offset 0x01f00000 \
  --os_version "${OS_VERSION:-15.0.0}" \
  --os_patch_level "${OS_PATCH_LEVEL:-2025-12}" \
  --cmdline "$CMDLINE" \
  --kernel "$WORK/kernel-with-dtb" \
  --ramdisk "$RAMDISK" \
  --dtb "$DTB" \
  --output "$OUTPUT"

python3 - "$OUTPUT" <<'PY'
import struct, sys
from pathlib import Path
img = Path(sys.argv[1]).read_bytes()
assert img[:8] == b'ANDROID!', 'bad ANDROID! magic'
ks, _, rs, _, _, _, _, ps, hv, _ = struct.unpack_from('<10I', img, 8)
ds, = struct.unpack_from('<I', img, 1648)
kdata = img[ps:ps + ks]
is_gz = kdata[:2] == bytes([0x1f, 0x8b])
appended_magic = kdata[-ds:-ds + 4].hex()
print(f'OK: {sys.argv[1]} size={len(img)} hv={hv} ps={ps} ks={ks} rs={rs} ds={ds} is_gz={is_gz} appended_dtb_magic={appended_magic}')
assert hv == 2 and ps == 4096 and is_gz and appended_magic == 'd00dfeed'
PY

sha256sum "$OUTPUT" 2>/dev/null || shasum -a 256 "$OUTPUT"

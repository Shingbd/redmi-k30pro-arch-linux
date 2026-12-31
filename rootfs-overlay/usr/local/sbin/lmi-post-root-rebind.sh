#!/bin/sh
# Rebind built-in PCIe Wi-Fi (QCA6390) after rootfs /lib/firmware is mounted
if [ -d /sys/bus/pci/devices/0000:01:00.0 ] && [ ! -e /sys/bus/pci/devices/0000:01:00.0/driver ]; then
  echo 0000:01:00.0 > /sys/bus/pci/drivers/ath11k_pci/bind 2>/dev/null || true
fi
# Start Qualcomm remoteprocs (ADSP/CDSP/SLPI) if they missed early firmware load
for rp in /sys/class/remoteproc/remoteproc*; do
  [ -f "$rp/state" ] || continue
  st=$(cat "$rp/state" 2>/dev/null)
  if [ "$st" = "offline" ]; then
    echo start > "$rp/state" 2>/dev/null || true
  fi
done
# Bind Qualcomm Venus hardware video encoder/decoder after /lib/firmware is mounted
if [ -d /sys/bus/platform/devices/aa00000.video-codec ] && [ ! -e /sys/bus/platform/devices/aa00000.video-codec/driver ]; then
  echo aa00000.video-codec > /sys/bus/platform/drivers/qcom-venus/bind 2>/dev/null || true
fi

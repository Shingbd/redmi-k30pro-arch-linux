# Redmi K30 Pro / POCO F2 Pro (`lmi`) Native Mainline Arch Linux ARM Guide

[中文](README.md) | **English**

A complete, battle-tested guide and toolkit for running **native mainline Linux 7.1 + Arch Linux ARM (`aarch64`)** on the **Redmi K30 Pro / POCO F2 Pro (codename `lmi`, Qualcomm SM8250 / Snapdragon 865)**. Includes the **6GB memory map patch, HyperOS 3 direct-boot packaging script, clean zero-proprietary-firmware prebuilt images (Release `v1.0.1`), automated firmware extraction/injection scripts, and live-tested dual pop-up camera breathing LEDs, smart power status daemon, Venus HW video codec, audio, and power monitoring utilities**.

> **Compliance & Firmware Boundary Notice**  
> This repository strictly follows the licensing and redistribution boundaries of upstream [`ccc007ccc/linux-sm8250-xiaomi-lmi`](https://github.com/ccc007ccc/linux-sm8250-xiaomi-lmi) and [`iurd/lmi-postmarketos`](https://github.com/iurd/lmi-postmarketos):  
> - **No proprietary Qualcomm/Xiaomi firmware is distributed** (no `a650_zap.*`, `adsp.mbn`, `venus.mbn`, `cdsp.mbn`, `slpi.mbn`, `htbtfw*`, `htnv*`, `ath11k` blobs, `wlan_mac.bin`, or `tfa98xx.cnt`).  
> - **No stock partition dumps** (`stock-boot.img`, `stock-dtbo.img`, `stock-recovery.img`, `stock-vbmeta.img`) and no rootfs containing personal keys or firmware are distributed.  
> - GitHub Release `v1.0.1` only provides **100% clean, zero-proprietary-firmware** GPL-2.0 mainline kernel images, the 6GB DTB, and a clean initramfs (`CLEAN_INITRAMFS_FIRMWARE_FILES=0`). Extract closed-source firmware from **your own phone** using the scripts in this repo.  
> - Scripts, configs, patches, and documentation in this repository are licensed under the MIT License; kernel images and device trees in Releases are licensed under GPL-2.0.

---

## 1. Tested Device & Environment

| Item | Tested Specification |
| --- | --- |
| Device | Redmi K30 Pro / POCO F2 Pro (codename `lmi`) |
| SoC | Qualcomm Snapdragon 865 (SM8250) |
| RAM / Storage | **6GB LPDDR4X + 128GB UFS 3.0** (`/dev/sda34`, ~107 GiB) |
| Bootloader | HyperOS 3 (Android 15/16 bootloader, `os_version=15.0.0`, `os_patch_level=2025-12`), **unlocked** |
| Recovery | TWRP 3.7.1 |
| Kernel | Mainline Linux `7.1.0-lmi-release+` (slim QCOM-only build) |
| Distro | Arch Linux ARM (`aarch64`) |
| Target Partition | **`recovery` partition** (see Gotcha #2 below) |

> **8GB RAM owners:** Do NOT flash the 6GB DTB directly. Dump your own `memory/reg` using Gotcha #1 or keep upstream `ccc007ccc`'s 8GB memory map.

---

## 2. Hardware Support Matrix (Live-Tested)

| Subsystem | Status | Notes |
| --- | --- | --- |
| CPU (8-core Kryo 585) | ✅ Working | Big/little scheduling and frequency scaling |
| RAM (6GB LPDDR4X) | ✅ Working | Exact 3-bank `memory@80000000` (`0x17cc00000` ≈ 5.95 GiB) |
| UFS 3.0 Storage (`sda34`) | ✅ Working | ~106 GiB usable ext4 rootfs, online `resize2fs` supported |
| zram Swap | ✅ Working | `zram-generator` with `zstd`, `min(ram / 2, 4096)` |
| Wi-Fi 6 (QCA6390 / `ath11k_pci`) | ✅ Working | Rebound post-mount via `lmi-post-root-rebind.service` |
| Bluetooth (QCA6390 / `btqca`) | ✅ Working | Requires your extracted `qca/htbtfw20.tlv` and `htnv20.bin` |
| USB ACM Serial + CDC-NCM Net | ✅ Working | Composite initramfs gadget: `ttyGS0` + `usb0` (`172.16.42.1/24`) |
| Display, Touch & Physical Keys | ✅ Working | `DRM_MSM` + `ams667uu01` panel, `fbcon=font:TER16x32` |
| Adreno 650 GPU + GMU | ✅ Working | GMU v2.1.8, 6 OPPs; pair upstream `a650_sqe.fw` (≥ v95 / `0x112`) with device-signed `a650_zap` |
| PM8150B Fuel Gauge + 75% Charge Limit | ✅ Working | Requires `CONFIG_IIO=y` + `QCOM_SPMI_ADC5` + `lmi-power` |
| Power & Thermal Monitor (`lmi-watt`) | ✅ Working | Live battery V/I/W, USB input wattage, CPU/battery/PMIC temps |
| Dual Pop-up Camera Breathing LEDs (`lmi-led`) | ✅ Working | Both Awinic `AW2015` chips (`0x31 @ 0x64`) on `/dev/i2c-9` + `/dev/i2c-16`; smart battery/charger states via `lmi-led-statusd` |
| Qualcomm Venus HW Video Codec | ✅ Working | Auto-bound `aa00000.video-codec` exposing `/dev/video15` (`qcom-venus-encoder`) & `/dev/video16` (`qcom-venus-decoder`) |
| PipeWire + `lmi` Audio (Speakers / Mic) | ✅ Working | `lmi_speaker`, `lmi_earpiece`, `lmi_virtual_speaker`, `lmi_bottom_mic`, `lmi_top_mic`, `lmi_stereo_mic`; verified playback + bottom mic capture (`rms=41.9, peak=426`) |
| Docker / Container Kernel Support | ✅ Working | `CGROUPS`, `NAMESPACES`, `OVERLAY_FS` kept enabled |
| ADSP / CDSP / SLPI | ✅ Started | Brought online by `lmi-post-root-rebind.service` |
| Cellular Modem (Calls / 4G / 5G) | ❌ Unsupported | Not adapted |
| Cameras / Fingerprint / Sensors | ❌ Unsupported | `LMI_CAMERA_UVC=0` in slim build; fingerprint & sensors not adapted |
| Proprietary Fast Charging / DP-out | ❌ Unsupported | Standard charging and charge-limit protection only |

---

## 3. Four Critical Gotchas (Save 10 Hours)

### Gotcha #1: 6GB Memory Map (Upstream Hardcodes 8GB -> Instant Hang)
Upstream `sm8250-xiaomi-lmi.dts` hardcodes an 8GB `memory@80000000` layout (up to `0x27fffffff`). When booting with an embedded/supplied DTB that ABL does not patch, the kernel allocates non-existent physical RAM early in boot and hangs with an empty `pstore`.

Reading `/sys/firmware/devicetree/base/memory/reg` from TWRP (`scripts/extract-backup-and-firmware-twrp.sh` dumps and decodes this automatically) gives the exact 6GB 3-bank table (`0x17cc00000` = `5.9492 GiB`):

```dts
memory@80000000 {
	device_type = "memory";
	reg = <0x0 0x80000000 0x0 0x3cc00000>,
	      <0x0 0xc0000000 0x0 0x80000000>,
	      <0x1 0x40000000 0x0 0xc0000000>;
};
```

> Included in [`patches/sm8250-xiaomi-lmi-6gb-led.patch`](patches/sm8250-xiaomi-lmi-6gb-led.patch).

### Gotcha #2: HyperOS 3 Bootloader Rejects Custom Images in `boot`
HyperOS 3 ABL stalls on the Redmi + unlocked logo when a custom mainline image is flashed to `boot` (even with `vbmeta` flags=0x3 or a copydown bootshim). Flashing a **standard direct-boot header v2 image (no copydown shim, DTB appended)** to the **`recovery` partition** boots straight into Arch Linux ARM in **~8 seconds**!

```text
Image.gz + sm8250-xiaomi-lmi.dtb  -->  --kernel
initramfs.cpio.gz                 -->  --ramdisk
sm8250-xiaomi-lmi.dtb             -->  --dtb
header_version=2, pagesize=4096, base=0x0,
kernel_offset=0x8000, ramdisk_offset=0x01000000,
tags_offset=0x100, dtb_offset=0x01f00000,
os_version=15.0.0, os_patch_level=2025-12
```

> Packaged automatically by [`scripts/pack-boot-direct.sh`](scripts/pack-boot-direct.sh). Boot Linux with `adb reboot recovery` or **Volume Up + Power**, leaving your stock `boot` partition untouched for easy Android / `fastboot` recovery.

### Gotcha #3: Mainline 7.1 Multiplatform Defconfig Is Too Large + Don't Drop `CONFIG_IIO`
- Merging `m1.config + m1-release.config` produces an uncompressed `Image` of ~56.5 MiB. Applying [`configs/lmi-slim.config`](configs/lmi-slim.config) strips non-QCOM platforms, debug info, and unrelated drivers down to **34.5 MiB** uncompressed (**14.7 MiB** `Image-slim-full-clean.gz`, **16.9 MiB** `boot-mainline-direct-clean.img`).
- **Critical pitfall:** Disabling `CONFIG_IIO` breaks PM8150B fuel gauge and charger probing:
  ```text
  platform c440000.spmi:pmic@2:fuel-gauge@4000: deferred probe pending
  qcom_spmi_temp_alarm: Unknown symbol devm_iio_channel_get
  ```
  Keep all of the following set to `=y` (already set in `configs/lmi-slim.config`):
  `CONFIG_IIO`, `CONFIG_QCOM_VADC_COMMON`, `CONFIG_QCOM_SPMI_ADC5`, `CONFIG_QCOM_SPMI_ADC_TM5`, `CONFIG_CHARGER_QCOM_SMB2`, `CONFIG_BATTERY_QCOM_FG`, `CONFIG_QCOM_SPMI_TEMP_ALARM`, `CONFIG_LEDS_QCOM_LPG`, `CONFIG_LEDS_QCOM_FLASH`, `CONFIG_QCOM_PBS`, `CONFIG_PWM`, and `CONFIG_I2C_CHARDEV`.

### Gotcha #4: Headless First Login, Wi-Fi 6 Rebind, Adreno 650 Firmware & `AW2015` LED
1. **Headless first login (no USB keyboard needed):** Upstream DTS masks `serial-getty@ttyGS0.service`, and stock `serial-getty@ttyGS0` lacks `-L` (stalling on CDC-ACM DCD). [`patches/initramfs-acm-ncm-getty.patch`](patches/initramfs-acm-ncm-getty.patch) configures an IAD-compliant **CDC-ACM + CDC-NCM composite USB gadget** (`0xef/0x02/0x01`, silently falling back to ACM-only if NCM is unavailable) and injects two runtime systemd units into `/run/systemd/system/` before `switch_root`:
   - `lmi-acm-getty.service`: `agetty -L --noclear 115200 ttyGS0 vt100`
   - `lmi-usb-net.service`: brings up `usb0` with `172.16.42.1/24` (marked unmanaged for NetworkManager)
2. **Post-root Wi-Fi 6 / Venus / remoteproc rebind:** QCA6390 (`0000:01:00.0`) and Qualcomm Venus (`aa00000.video-codec`) probe before `/lib/firmware` is mounted. [`rootfs-overlay/etc/systemd/system/lmi-post-root-rebind.service`](rootfs-overlay/etc/systemd/system/lmi-post-root-rebind.service) rebinds `ath11k_pci`, starts any `offline` remoteprocs (ADSP/CDSP/SLPI), and binds `qcom-venus` (`/dev/video15` & `/dev/video16`) after `local-fs.target`.
3. **Adreno 650 SQE version mismatch:** Stock `a650_sqe.fw` triggers `Have version 93 need at least 95` on Linux 7.1. **Working combination:** fetch upstream `a650_sqe.fw` (tested `dw1=0x016dd112`, i.e., `0x112` / decimal `274`) and `a650_gmu.bin` from [`linux-firmware`](https://git.kernel.org/pub/scm/linux/kernel/git/firmware/linux-firmware.git/plain/qcom/), while **keeping your device-signed `qcom/sm8250/xiaomi/lmi/a650_zap.{mdt,b00,b01,b02,elf}`** intact (never overwrite `a650_zap`!).
4. **Dual pop-up camera breathing LEDs (two `AW2015` chips):** Decompiling `stock-dtbo.img` (entry 23) shows **two separate `AW2015` controllers** (`compatible = "awinic,aw2015_led"`) on `qupv3_se9_i2c` (`a84000.i2c`) and `qupv3_se16_i2c` (`888000.i2c`). Mainline `sm8250.dtsi` leaves parent **`&qupv3_id_2` (`8c0000.geniqup`)** disabled, and `&gpi_dma2` requires **`qcom,gpi-ee-offset = <0x6000>;`** (matching `stock-boot.img`). With both fixed, both chips enumerate cleanly at **`/dev/i2c-9 @ 0x64`** and **`/dev/i2c-16 @ 0x64`** (`chip_id=0x31`). [`rootfs-overlay/usr/local/bin/lmi-led`](rootfs-overlay/usr/local/bin/lmi-led) auto-scans all `/dev/i2c-*` buses, and `lmi-led-statusd.service` drives smart power-state colors.

---

## 4. Repository Layout

```text
├── configs/
│   └── lmi-slim.config                      # QCOM-only slim kernel config fragment (keeps IIO/LED/Docker)
├── patches/
│   ├── sm8250-xiaomi-lmi-6gb-led.patch      # 6GB memory map + unmask ttyGS0 + i2c9/i2c16 + pm8150l_flash
│   └── initramfs-acm-ncm-getty.patch        # ACM+NCM composite USB + lmi-acm-getty + lmi-usb-net
├── scripts/
│   ├── extract-backup-and-firmware-twrp.sh  # Read-only TWRP backup, memory/reg dump & firmware extractor
│   ├── inject-firmware.sh                   # ELF32/64 pil-squasher + DTS-aligned firmware injector
│   └── pack-boot-direct.sh                  # Standard header v2 direct-boot packer & verifier
├── rootfs-overlay/
│   ├── usr/local/bin/lmi-led                # Dual AW2015 breathing LED CLI (auto-scans i2c-9/i2c-16)
│   ├── usr/local/bin/lmi-watt               # Live voltage/current/wattage/thermal CLI
│   ├── usr/local/sbin/lmi-led-statusd       # Smart battery/charger LED status daemon
│   ├── usr/local/sbin/lmi-post-root-rebind.sh # Rebinds Wi-Fi 6, remoteprocs & Venus video codec
│   └── etc/
│       ├── modprobe.d/lmi-blacklist-fastrpc.conf
│       └── systemd/
│           ├── zram-generator.conf
│           └── system/
│               ├── lmi-post-root-rebind.service
│               ├── lmi-led-statusd.service
│               └── lmi-headless-indicator.service
├── LICENSE
├── README.md
└── README_EN.md
```

---

## 5. Path 1 (Fastest): Deploy with Clean Prebuilt Release Images

### Step 1: Read-Only Backup & Firmware Extraction in TWRP

> Boot your unlocked phone into TWRP with `adb` enabled. This script is strictly read-only and modifies nothing on the device.

```bash
git clone https://github.com/Shingbd/redmi-k30pro-arch-linux.git
cd redmi-k30pro-arch-linux
./scripts/extract-backup-and-firmware-twrp.sh ./device-backup
```

Verify the printed `memory@80000000` matches the 6GB layout before using the prebuilt DTB. **Keep `./device-backup/` private — never upload it publicly.**

### Step 2: Download & Verify Release `v1.0.1`

Download from [Releases `v1.0.1`](https://github.com/Shingbd/redmi-k30pro-arch-linux/releases/tag/v1.0.1) (includes the `qupv3_id_2` + `gpi_dma2` dual-LED fix):
- `boot-mainline-direct-clean.img` (`17,752,064` bytes, SHA256: `9fcf5533cc771367dd4acef1eb15229170f0294089cbd93290afcb798344050a`)
- `Image-slim-full-clean.gz` (`15,385,581` bytes, SHA256: `864e54b77e7a428918dee6c7b37047cd4d2cd948c3970c34e0d0a3374d933021`)
- `sm8250-xiaomi-lmi-6gb.dtb` (`130,567` bytes, SHA256: `26e1e7bc9693564c41c6b97a302ff3eb833a9087f5cf0e48a532a767b43d6b25`)
- `initramfs-sm8250-xiaomi-lmi-clean.cpio.gz` (`2,096,074` bytes, SHA256: `23c1c116859261c7e379c1960ff3db78cb165138c9cbc89f817a5e174d4e15a7`)
- `SHA256SUMS`

```bash
sha256sum -c SHA256SUMS
```

### Step 3: Prepare Arch Linux ARM Rootfs & Inject Firmware

Download `ArchLinuxARM-aarch64-latest.tar.gz` from [Arch Linux ARM](http://os.archlinuxarm.org/os/ArchLinuxARM-aarch64-latest.tar.gz) (or a mirror), then unpack and prepare on a Linux host:

```bash
# 1. Extract official Arch Linux ARM tarball (as root)
mkdir -p ./rootfs
sudo tar --numeric-owner -xpf ArchLinuxARM-aarch64-latest.tar.gz -C ./rootfs

# 2. Inject your own extracted firmware (runs pil-squasher and maps DTS paths)
sudo ./scripts/inject-firmware.sh ./device-backup/firmware ./rootfs

# 3. Update Adreno 650 a650_sqe.fw to upstream >= v95 (KEEP your device-signed a650_zap.*!)
curl -fsSL https://git.kernel.org/pub/scm/linux/kernel/git/firmware/linux-firmware.git/plain/qcom/a650_sqe.fw \
  | sudo tee ./rootfs/lib/firmware/qcom/a650_sqe.fw >/dev/null
curl -fsSL https://git.kernel.org/pub/scm/linux/kernel/git/firmware/linux-firmware.git/plain/qcom/a650_gmu.bin \
  | sudo tee ./rootfs/lib/firmware/qcom/a650_gmu.bin >/dev/null

# 4. Install live-tested overlay utilities & systemd units (dual LED daemon, Venus rebind, screen-off)
sudo cp -a ./rootfs-overlay/. ./rootfs/
sudo chroot ./rootfs systemctl enable lmi-post-root-rebind.service lmi-led-statusd.service lmi-headless-indicator.service

# 5. Ensure /etc/fstab matches the initramfs default root label
echo 'LABEL=ubuntu-rootfs / ext4 defaults,noatime 0 1' | sudo tee ./rootfs/etc/fstab >/dev/null

# 6. (Recommended) Inject your SSH public key (never copy private keys!)
sudo mkdir -p ./rootfs/root/.ssh ./rootfs/home/alarm/.ssh
sudo cp ~/.ssh/id_ed25519.pub ./rootfs/root/.ssh/authorized_keys
sudo cp ~/.ssh/id_ed25519.pub ./rootfs/home/alarm/.ssh/authorized_keys
sudo chmod 700 ./rootfs/root/.ssh ./rootfs/home/alarm/.ssh
sudo chmod 600 ./rootfs/root/.ssh/authorized_keys ./rootfs/home/alarm/.ssh/authorized_keys

# 7. Optional: install openssh, networkmanager, sudo, zram-generator, mesa, vulkan-freedreno
#    and lmi-power from upstream ccc007ccc/sm8250-xiaomi-lmi-rootfs

# 8. Pack tarball ready for TWRP extraction
sudo tar --numeric-owner -czpf ./arch-lmi-rootfs-ready.tar.gz -C ./rootfs .
```

> **Early-boot GPU/BT tip:** To load `qca/htbtfw20.tlv`, `htnv20.bin`, and `a650_*` at `t=0.68s` before rootfs mount, follow Path 2 to place your own firmware inside `sm8250-xiaomi-lmi-initramfs/local/firmware/` and rebuild the initramfs and kernel image.

### Step 4: Flash Rootfs to `/dev/block/sda34` (WARNING: Wipes Userdata!)

```bash
# Phone booted into TWRP with adb ready
adb shell "mkfs.ext4 -F -L ubuntu-rootfs /dev/block/sda34 && mkdir -p /mnt/linuxroot && mount -t ext4 /dev/block/sda34 /mnt/linuxroot"
adb push ./arch-lmi-rootfs-ready.tar.gz /mnt/linuxroot/arch-lmi-rootfs-ready.tar.gz
adb shell "cd /mnt/linuxroot && tar --numeric-owner -xpf arch-lmi-rootfs-ready.tar.gz && rm -f arch-lmi-rootfs-ready.tar.gz && ls -la etc/os-release sbin/init && sync && cd / && umount /mnt/linuxroot"
```

### Step 5: Flash `boot-mainline-direct-clean.img` to **`recovery`** & Boot

```bash
adb reboot bootloader
fastboot devices
fastboot flash recovery ./boot-mainline-direct-clean.img
fastboot reboot recovery
```

Arch Linux ARM boots to a login prompt in ~8 seconds!

### Step 6: First Login, Resize & Wi-Fi 6

- **USB serial console:**
  ```bash
  screen /dev/cu.usbmodem* 115200   # macOS
  # or Linux: screen /dev/ttyACM0 115200
  ```
- **USB NCM SSH:** Assign `172.16.42.2/24` to the new USB network interface on your computer, then:
  ```bash
  ssh alarm@172.16.42.1   # default Arch Linux ARM password: alarm (change immediately!)
  ```
- **Online filesystem resize** (if flashed from a smaller ext4 image):
  ```bash
  sudo resize2fs /dev/sda34
  df -h /
  ```
- **Connect to Wi-Fi 6** (`lmi-post-root-rebind.service` automatically binds `wlan0`):
  ```bash
  nmcli device wifi list
  sudo nmcli device wifi connect "<YOUR_SSID>" password "<YOUR_PASSWORD>"
  ```

---

## 6. Utility Usage

### Dual Pop-up Camera Breathing LEDs: `lmi-led` & `lmi-led-statusd.service`
`lmi-led` automatically scans all `/dev/i2c-*` buses and drives both `AW2015` chips (`/dev/i2c-9` and `/dev/i2c-16` @ `0x64`), or target one with `--dev`:
```bash
sudo lmi-led status                          # Check both AW2015 chips
sudo lmi-led breathe white 90                # White breathing on both LEDs
sudo lmi-led --dev /dev/i2c-9 on cyan 80     # Steady cyan on LED #1 only
sudo lmi-led off                             # Turn both LEDs off
```
When enabled, `lmi-led-statusd.service` updates both LEDs automatically:
- **Plugged in (> 15%)**: white breathing
- **Unplugged (> 20%)**: yellow breathing
- **Low battery (≤ 20% unplugged, or ≤ 15%)**: steady red

### Qualcomm Venus HW Video Codec & PipeWire Audio
`lmi-post-root-rebind.service` automatically binds `aa00000.video-codec` after boot:
```bash
v4l2-ctl --list-devices          # Lists qcom-venus-encoder (/dev/video15) and qcom-venus-decoder (/dev/video16)
wpctl status                     # PipeWire exposes lmi_speaker, lmi_earpiece, lmi_virtual_speaker, lmi_bottom_mic, lmi_top_mic, lmi_stereo_mic
```

### Live Power & Thermals: `lmi-watt`
```bash
lmi-watt
# Example output:
# 电量: 75% (Not charging, 策略: inhibit-charge)
# 电池: 4.020 V  +0.0 mA  (+0.00 W, 负=放电/正=充电)
# USB : 5.012 V  420.5 mA  (整机输入约 2.11 W, VPH=4.035 V)
# 温度: CPU 38.4°C | 电池 31.2°C | PMIC 36.8°C
```

### Charge Limit & Backlight: `lmi-power` (from upstream `sm8250-xiaomi-lmi-rootfs`)
```bash
sudo lmi-power backlight off     # Turn screen off for headless server use
sudo lmi-power backlight on
```
> `lmi-headless-indicator.service` now handles screen-off only (`lmi-power backlight off`), while `lmi-led-statusd.service` manages both LEDs. Run `sudo systemctl disable lmi-headless-indicator.service` if you want the screen to stay on.

---

## 7. Rolling Back to Stock Android / TWRP

Because only `recovery` and `userdata` (`sda34`) are touched, the stock `boot` partition remains intact:
- Hold **Volume Down + Power** to enter bootloader `fastboot`.
- Flash back your backed-up stock `recovery` (or TWRP):
  ```bash
  fastboot flash recovery ./device-backup/stock-recovery.img
  # If needed, also restore stock boot:
  fastboot flash boot ./device-backup/stock-boot.img
  fastboot reboot
  ```

---

## 8. Path 2 (Build from Source)

> Build on **ARM64 Linux** (e.g., an Ubuntu 24.04 ARM64 Lima VM on Apple Silicon Mac) using a native `ext4` filesystem. **Do NOT check out Linux kernel sources on macOS APFS** — default case-insensitivity clobbers 12 pairs of `netfilter` files!

### 1. Install Build Dependencies (Ubuntu 24.04)
```bash
sudo apt update && sudo apt install -y \
  clang lld llvm gcc bc bison flex libssl-dev libelf-dev cpio \
  fakeroot busybox-static git python3 device-tree-compiler e2fsprogs \
  android-sdk-libsparse-utils mkbootimg
```

### 2. Clone Upstream Repos & Apply Patches
```bash
git clone --depth 1 https://github.com/ccc007ccc/linux-sm8250-xiaomi-lmi.git
git clone https://github.com/ccc007ccc/sm8250-xiaomi-lmi-initramfs.git
git clone https://github.com/ccc007ccc/sm8250-xiaomi-lmi-boot.git
git clone https://github.com/ccc007ccc/sm8250-xiaomi-lmi-rootfs.git

git -C linux-sm8250-xiaomi-lmi apply /path/to/redmi-k30pro-arch-linux/patches/sm8250-xiaomi-lmi-6gb-led.patch
git -C sm8250-xiaomi-lmi-initramfs apply /path/to/redmi-k30pro-arch-linux/patches/initramfs-acm-ncm-getty.patch
```

### 3. Build initramfs
- For a **clean zero-firmware** image: leave `sm8250-xiaomi-lmi-initramfs/local/firmware/` empty.
- For **early-boot GPU & BT firmware** (private local build only): place `qca/{htbtfw20.tlv,htnv20.bin}`, your device-signed `qcom/sm8250/xiaomi/lmi/a650_zap.*`, and upstream `qcom/{a650_sqe.fw,a650_gmu.bin}` in `local/firmware/`.

```bash
cd sm8250-xiaomi-lmi-initramfs
LMI_CAMERA_UVC=0 BTMGMT_CC=/usr/bin/gcc CPIO=/usr/bin/cpio \
  ./scripts/build-initramfs.sh ./out
CPIO=/usr/bin/cpio ./scripts/check-initramfs.sh ./out/initramfs-sm8250-xiaomi-lmi.cpio.gz
cd ..
```

### 4. Configure & Compile the Slim Kernel
Update `CONFIG_INITRAMFS_SOURCE` in `linux-sm8250-xiaomi-lmi/lmi/configs/m1.config` to point to the absolute path of `initramfs-sm8250-xiaomi-lmi.cpio.gz`, then:

```bash
mkdir -p out-slim
KSRC=linux-sm8250-xiaomi-lmi
"$KSRC/scripts/kconfig/merge_config.sh" -m -O out-slim \
  "$KSRC/arch/arm64/configs/defconfig" \
  "$KSRC/lmi/configs/m1.config" \
  "$KSRC/lmi/configs/m1-release.config" \
  /path/to/redmi-k30pro-arch-linux/configs/lmi-slim.config

make -C "$KSRC" O="$PWD/out-slim" ARCH=arm64 LLVM=1 olddefconfig
make -C "$KSRC" O="$PWD/out-slim" ARCH=arm64 LLVM=1 -j"$(nproc)" Image.gz qcom/sm8250-xiaomi-lmi.dtb
```

### 5. Pack the Direct-Boot Image
```bash
./scripts/pack-boot-direct.sh \
  out-slim/arch/arm64/boot/Image.gz \
  out-slim/arch/arm64/boot/dts/qcom/sm8250-xiaomi-lmi.dtb \
  sm8250-xiaomi-lmi-initramfs/out/initramfs-sm8250-xiaomi-lmi.cpio.gz \
  boot-mainline-direct.img
```

---

## 9. Credits & References

- [`ccc007ccc/linux-sm8250-xiaomi-lmi`](https://github.com/ccc007ccc/linux-sm8250-xiaomi-lmi) — `lmi` mainline Linux kernel, DTS, initramfs & `lmi-power`
- [`ccc007ccc/sm8250-xiaomi-lmi-initramfs`](https://github.com/ccc007ccc/sm8250-xiaomi-lmi-initramfs)
- [`ccc007ccc/sm8250-xiaomi-lmi-boot`](https://github.com/ccc007ccc/sm8250-xiaomi-lmi-boot)
- [`ccc007ccc/sm8250-xiaomi-lmi-rootfs`](https://github.com/ccc007ccc/sm8250-xiaomi-lmi-rootfs)
- [`iurd/lmi-postmarketos`](https://github.com/iurd/lmi-postmarketos) — HyperOS 3 `lmi` direct-boot & `recovery` partition workaround
- [Arch Linux ARM](https://archlinuxarm.org/) and the Linux mainline community

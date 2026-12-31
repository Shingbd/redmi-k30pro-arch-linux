# Redmi K30 Pro / POCO F2 Pro (`lmi`) 原生主线 Arch Linux ARM 刷机指南

**中文** | [English](README_EN.md)

将 **Redmi K30 Pro / POCO F2 Pro（代号 `lmi`，高通 SM8250 / 骁龙 865）** 刷入原生主线 **Linux 7.1 + Arch Linux ARM (`aarch64`)** 的完整实战仓库，包含 **6GB 内存表补丁、HyperOS 3 bootloader 直启打包脚本、纯净无闭源固件预编译镜像（Release `v1.0.1`）、固件自动提取/注入脚本、以及实机验证过的双升降摄像头呼吸灯/智能电源状态灯/Venus 硬件编解码/音频/功耗监控方案**。

> **重要合规声明（版权与固件边界）**  
> 本仓库严格遵循上游 [`ccc007ccc/linux-sm8250-xiaomi-lmi`](https://github.com/ccc007ccc/linux-sm8250-xiaomi-lmi) 与 [`iurd/lmi-postmarketos`](https://github.com/iurd/lmi-postmarketos) 的协议边界：  
> - **不分发任何高通/小米闭源私有固件**（如 `a650_zap.*`、`adsp.mbn`、`venus.mbn`、`cdsp.mbn`、`slpi.mbn`、`htbtfw*`、`htnv*`、`ath11k` 私有 blob、`wlan_mac.bin`、`tfa98xx.cnt`）  
> - **不分发原厂分区备份**（`stock-boot.img`、`stock-dtbo.img`、`stock-recovery.img`、`stock-vbmeta.img`）及含个人密钥的 rootfs  
> - GitHub Release `v1.0.1` 仅提供 **100% 纯净无私有固件** 的 GPL-2.0 主线内核、6GB DTB 与纯净 initramfs（`CLEAN_INITRAMFS_FIRMWARE_FILES=0`），所有闭源固件均需通过本仓库脚本从**你自己手机**的分区中提取并注入。  
> - 本仓库的脚本、配置、补丁与文档采用 MIT 许可证；Release 中的 Linux 内核镜像与设备树遵循 GPL-2.0。

---

## 1. 适用机型与实测环境

| 项目 | 实测规格 |
| --- | --- |
| 机型 | Redmi K30 Pro / POCO F2 Pro（代号 `lmi`） |
| SoC | 高通 Snapdragon 865 (SM8250) |
| 内存 / 存储 | **6GB LPDDR4X + 128GB UFS 3.0**（`/dev/sda34` 约 107 GiB） |
| Bootloader | HyperOS 3（Android 15/16 bootloader，`os_version=15.0.0`, `os_patch_level=2025-12`），**已解锁 BL** |
| Recovery | TWRP 3.7.1 |
| 内核版本 | Mainline Linux `7.1.0-lmi-release+`（QCOM-only 精简版） |
| 发行版 | Arch Linux ARM (`aarch64`) |
| 刷入分区 | **`recovery` 分区**（详见下文第 3 节踩坑实录 #2） |

> 8GB 版用户请勿直接套用本仓库 6GB 内存表 DTB，请按第 3 节 #1 方法核对实机 `memory/reg` 或直接使用上游 `ccc007ccc` 的 8GB 内存表。

---

## 2. 完整硬件实测支持矩阵

| 模块 | 状态 | 说明 |
| --- | --- | --- |
| CPU（8 核 Kryo 585） | ✅ 正常 | 大小核调度与频率调节正常 |
| 内存（6GB LPDDR4X） | ✅ 正常 | 实机精确 3 段 `memory@80000000`（`0x17cc00000` ≈ 5.95 GiB） |
| UFS 3.0 存储（`sda34`） | ✅ 正常 | 约 106 GiB 可用 ext4 分区，支持 `resize2fs` 在线扩容 |
| zram 交换分区 | ✅ 正常 | `zram-generator` 配置 `zstd` 压缩，`min(ram / 2, 4096)` |
| Wi-Fi 6（QCA6390 / `ath11k_pci`） | ✅ 正常 | 开机后通过 `lmi-post-root-rebind.service` 重绑启用 |
| 蓝牙（QCA6390 / `btqca`） | ✅ 正常 | 需从自己手机提取 `qca/htbtfw20.tlv`、`htnv20.bin` |
| USB ACM 串口 + CDC-NCM 网卡 | ✅ 正常 | initramfs 复合 gadget：`ttyGS0` 串口 + `usb0` (`172.16.42.1/24`) |
| 屏幕显示、触控与物理按键 | ✅ 正常 | `DRM_MSM` + `ams667uu01` 面板，`fbcon=font:TER16x32` |
| Adreno 650 GPU + GMU | ✅ 正常 | GMU v2.1.8，6 档调频；需上游 `a650_sqe.fw` (≥ v95 / `0x112`) + 原机 `a650_zap` |
| PM8150B 电量计 + 75% 限充 | ✅ 正常 | 依赖 `CONFIG_IIO=y` + `QCOM_SPMI_ADC5` + `lmi-power` |
| 功耗与温度监控（`lmi-watt`） | ✅ 正常 | 实时读取电压/电流/瓦数/USB 输入功率/三路温度 |
| 双升降摄像头呼吸灯（`lmi-led` + 智能电态） | ✅ 正常 | `/dev/i2c-9` + `/dev/i2c-16` 双 `AW2015`（ID `0x31` @ `0x64`）全受控；`lmi-led-statusd` 自动切换充放电/低电灯效 |
| Qualcomm Venus 硬件视频编解码 | ✅ 正常 | 开机自动重绑 `aa00000.video-codec`，`/dev/video15`（编码器）与 `/dev/video16`（解码器）全通 |
| PipeWire + `lmi` 音频（扬声器/听筒/麦克风） | ✅ 正常 | `lmi_speaker` / `lmi_earpiece` / `lmi_virtual_speaker` / `lmi_bottom_mic` / `lmi_top_mic` / `lmi_stereo_mic` 全通；实测扬声器发声 + 底麦录音有效（`rms=41.9, peak=426`） |
| Docker / 容器内核支持 | ✅ 正常 | 已保留 `CGROUPS`、`NAMESPACES`、`OVERLAY_FS` 等容器必需特性 |
| ADSP / CDSP / SLPI | ✅ 启动 | 开机后由 `lmi-post-root-rebind.service` 拉起 |
| 蜂窝基带（通话/4G/5G） | ❌ 不支持 | 未适配 |
| 相机 / 指纹 / 传感器 | ❌ 不支持 | 精简镜像关闭 `LMI_CAMERA_UVC=0`，指纹与传感器未适配 |
| 私有快充协议 / Type-C DP 输出 | ❌ 不支持 | 仅标准充电与限充保护 |

---

## 3. 四大核心踩坑实录（省 10 小时）

### 坑 #1：6GB 版专属内存表（上游硬编码 8GB 导致黑屏挂死）
上游 `sm8250-xiaomi-lmi.dts` 的 `memory@80000000` 硬编码了 8GB 物理地址（最高到 `0x27fffffff`）。若使用内嵌 DTB 启动且 bootloader 未覆盖该节点，内核早期从不存在的高地址分配内存时会直接卡死且 `pstore` 为空。

在 TWRP 中读取实机 `/sys/firmware/devicetree/base/memory/reg`（`scripts/extract-backup-and-firmware-twrp.sh` 会自动打印），6GB 版精确 3 段内存表（合计 `0x17cc00000` = `5.9492 GiB`）如下：

```dts
memory@80000000 {
	device_type = "memory";
	reg = <0x0 0x80000000 0x0 0x3cc00000>,
	      <0x0 0xc0000000 0x0 0x80000000>,
	      <0x1 0x40000000 0x0 0xc0000000>;
};
```

> 对应补丁见 [`patches/sm8250-xiaomi-lmi-6gb-led.patch`](patches/sm8250-xiaomi-lmi-6gb-led.patch)。

### 坑 #2：HyperOS 3 bootloader 拒绝 `boot` 分区自定义镜像
实测 HyperOS 3 的 ABL 会卡在 Redmi + 解锁图标，拒绝 `boot` 分区内的自定义主线镜像（即使 `vbmeta` flags=0x3 且尝试 copydown bootshim）；而**将标准主线直启格式（无 copydown shim，header v2，附加 DTB）刷入 `recovery` 分区**可直接 8 秒点亮进入 Arch Linux ARM！

```text
Image.gz + sm8250-xiaomi-lmi.dtb  -->  --kernel
initramfs.cpio.gz                 -->  --ramdisk
sm8250-xiaomi-lmi.dtb             -->  --dtb
header_version=2, pagesize=4096, base=0x0,
kernel_offset=0x8000, ramdisk_offset=0x01000000,
tags_offset=0x100, dtb_offset=0x01f00000,
os_version=15.0.0, os_patch_level=2025-12
```

> 打包命令已封装为 [`scripts/pack-boot-direct.sh`](scripts/pack-boot-direct.sh)。刷入 `recovery` 后可通过 `adb reboot recovery` 或关机按住 **音量上 + 电源键** 启动 Linux，且原厂 `boot` 分区完全不受影响（可随时切回 Android 或进入 `fastboot`）。

### 坑 #3：7.1 多平台 defconfig 体积过大 + 裁剪误伤 `CONFIG_IIO`
- 上游合并 `m1.config + m1-release.config` 后的未压缩内核 `Image` 达 ~56.5 MiB。通过 [`configs/lmi-slim.config`](configs/lmi-slim.config) 裁掉所有非高通平台、调试符号与无关驱动后，体积压至 **34.5 MiB**（压缩后 `Image-slim-full-clean.gz` 仅 **14.7 MiB**，最终 `boot-mainline-direct-clean.img` 仅 **16.9 MiB**）。
- **关键防坑**：初次裁剪误关了 `CONFIG_IIO`，导致实机出现：
  ```text
  platform c440000.spmi:pmic@2:fuel-gauge@4000: deferred probe pending
  qcom_spmi_temp_alarm: Unknown symbol devm_iio_channel_get
  ```
  必须确保以下选项全为 `=y`（已写入 `configs/lmi-slim.config`）：
  `CONFIG_IIO`、`CONFIG_QCOM_VADC_COMMON`、`CONFIG_QCOM_SPMI_ADC5`、`CONFIG_QCOM_SPMI_ADC_TM5`、`CONFIG_CHARGER_QCOM_SMB2`、`CONFIG_BATTERY_QCOM_FG`、`CONFIG_QCOM_SPMI_TEMP_ALARM`、`CONFIG_LEDS_QCOM_LPG`、`CONFIG_LEDS_QCOM_FLASH`、`CONFIG_QCOM_PBS`、`CONFIG_PWM`、`CONFIG_I2C_CHARDEV`。

### 坑 #4：无键盘首登、Wi-Fi 6 重绑、Adreno 650 固件版本与 `AW2015` 呼吸灯
1. **无外接键盘首登**：上游 DTS 默认带 `systemd.mask=serial-getty@ttyGS0.service`，且普通 `serial-getty@ttyGS0` 缺 `-L` 会卡在 CDC-ACM 的 DCD 载波等待。[`patches/initramfs-acm-ncm-getty.patch`](patches/initramfs-acm-ncm-getty.patch) 将 USB gadget 升级为符合 IAD 规范的 **CDC-ACM + CDC-NCM 复合设备**（`0xef/0x02/0x01`，若内核无 NCM 自动回退 ACM），并在 `switch_root` 前向 `/run/systemd/system/` 注入：
   - `lmi-acm-getty.service`：`agetty -L --noclear 115200 ttyGS0 vt100`
   - `lmi-usb-net.service`：自动拉起 `usb0` 并配置 `172.16.42.1/24`（同时在 NetworkManager 设为 unmanaged 防止抢管）
2. **Wi-Fi 6 / Venus 硬编解码 / remoteproc 开机后重绑**：QCA6390（PCIe `0000:01:00.0`）与 Qualcomm Venus（`aa00000.video-codec`）在早期探测时 rootfs `/lib/firmware` 尚未挂载，需启用 [`rootfs-overlay/etc/systemd/system/lmi-post-root-rebind.service`](rootfs-overlay/etc/systemd/system/lmi-post-root-rebind.service) 在 `local-fs.target` 之后重新 bind `ath11k_pci`、拉起处于 `offline` 状态的 remoteproc（ADSP/CDSP/SLPI）并绑定 `qcom-venus`（生成 `/dev/video15` 与 `/dev/video16`）。
3. **Adreno 650 SQE 版本要求**：从原厂提取的 `a650_sqe.fw` 为旧版（内核报错 `Have version 93 need at least 95`）。**正确组合**：从上游 [`linux-firmware`](https://git.kernel.org/pub/scm/linux/kernel/git/firmware/linux-firmware.git/plain/qcom/) 获取新版 `a650_sqe.fw`（实测 `dw1=0x016dd112`，即 `0x112` / 十进制 `274`）与 `a650_gmu.bin`，**同时必须保留从自己手机提取的签名版 `qcom/sm8250/xiaomi/lmi/a650_zap.{mdt,b00,b01,b02,elf}`**（切勿用通用文件覆盖 `a650_zap`！）。
4. **双升降摄像头顶部呼吸灯（双 `AW2015`）**：反编译原厂 `stock-dtbo.img`（entry 23）发现升降摄像头上共有 **2 颗独立 `AW2015`**（`compatible = "awinic,aw2015_led"`，分别位于 `qupv3_se9_i2c` / `a84000.i2c` 和 `qupv3_se16_i2c` / `888000.i2c`）。主线 Linux 7.1 `sm8250.dtsi` 默认未开启父节点 **`&qupv3_id_2` (`8c0000.geniqup`)**，且 `&gpi_dma2` 必须显式配置 **`qcom,gpi-ee-offset = <0x6000>;`**（与 `stock-boot.img` 一致），补齐后两颗芯片均在 **`/dev/i2c-9 @ 0x64`** 与 **`/dev/i2c-16 @ 0x64`** 识别（`chip_id=0x31`）。通过 [`rootfs-overlay/usr/local/bin/lmi-led`](rootfs-overlay/usr/local/bin/lmi-led) 自动扫描双总线统一控制，或启用 `lmi-led-statusd.service` 按电源状态自动变色。

---

## 4. 仓库结构

```text
├── configs/
│   └── lmi-slim.config                      # QCOM-only 精简内核配置片段（保留 IIO/LED/Container）
├── patches/
│   ├── sm8250-xiaomi-lmi-6gb-led.patch      # 6GB 内存表 + 移除 ttyGS0 mask + i2c9/i2c16 + pm8150l_flash
│   └── initramfs-acm-ncm-getty.patch        # ACM+NCM 复合 USB + lmi-acm-getty + lmi-usb-net
├── scripts/
│   ├── extract-backup-and-firmware-twrp.sh  # 只读 TWRP 分区备份、memory/reg 读取与固件提取
│   ├── inject-firmware.sh                   # ELF32/64 pil-squasher + 按 DTS 路径注入固件
│   └── pack-boot-direct.sh                  # 标准 header v2 直启镜像打包与校验
├── rootfs-overlay/
│   ├── usr/local/bin/lmi-led                # 双 AW2015 升降摄像头呼吸灯 CLI（自动扫描 i2c-9/i2c-16）
│   ├── usr/local/bin/lmi-watt               # 实时电压/电流/瓦数/三路温度监测 CLI
│   ├── usr/local/sbin/lmi-led-statusd       # 智能电态灯效守护进程（充放电/低电自动切换）
│   ├── usr/local/sbin/lmi-post-root-rebind.sh # Wi-Fi 6 / remoteproc / Venus 硬编解码自动重绑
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

## 5. 路线 1（最快）：使用预编译纯净镜像部署

### 步骤 1：在 TWRP 中只读备份原厂分区并提取你自己的固件

> 手机需已解锁 Bootloader 并进入 TWRP（`adb` 可用）。此脚本完全只读，不会改动手机任何分区。

```bash
git clone https://github.com/Shingbd/redmi-k30pro-arch-linux.git
cd redmi-k30pro-arch-linux
./scripts/extract-backup-and-firmware-twrp.sh ./device-backup
```

脚本会检查并打印你的实机 `memory@80000000`（请确认是 6GB 版再使用本仓库预编译 DTB），同时提取 `stock-boot.img`、`stock-dtbo.img`、`stock-recovery.img`、`stock-vbmeta.img` 与 `device-backup/firmware/`。**请妥善保管 `./device-backup/`，切勿公开上传。**

### 步骤 2：下载 Release `v1.0.1` 纯净镜像并校验

从 [Releases `v1.0.1`](https://github.com/Shingbd/redmi-k30pro-arch-linux/releases/tag/v1.0.1) 下载（已包含 `qupv3_id_2` + `gpi_dma2` 双灯修复）：
- `boot-mainline-direct-clean.img`（`17,752,064` bytes，SHA256：`9fcf5533cc771367dd4acef1eb15229170f0294089cbd93290afcb798344050a`）
- `Image-slim-full-clean.gz`（`15,385,581` bytes，SHA256：`864e54b77e7a428918dee6c7b37047cd4d2cd948c3970c34e0d0a3374d933021`）
- `sm8250-xiaomi-lmi-6gb.dtb`（`130,567` bytes，SHA256：`26e1e7bc9693564c41c6b97a302ff3eb833a9087f5cf0e48a532a767b43d6b25`）
- `initramfs-sm8250-xiaomi-lmi-clean.cpio.gz`（`2,096,074` bytes，SHA256：`23c1c116859261c7e379c1960ff3db78cb165138c9cbc89f817a5e174d4e15a7`）
- `SHA256SUMS`

```bash
sha256sum -c SHA256SUMS
```

### 步骤 3：准备 Arch Linux ARM rootfs 并注入固件与工具

从 [Arch Linux ARM 官方](http://os.archlinuxarm.org/os/ArchLinuxARM-aarch64-latest.tar.gz)（或国内清华/中科大镜像）下载 `ArchLinuxARM-aarch64-latest.tar.gz`，在 Linux 环境下解包并配置：

```bash
# 1. 创建工作目录并解包官方 Arch Linux ARM（需要 root）
mkdir -p ./rootfs
sudo tar --numeric-owner -xpf ArchLinuxARM-aarch64-latest.tar.gz -C ./rootfs

# 2. 注入你自己手机的闭源固件（自动完成 pil-squasher 合并与路径映射）
sudo ./scripts/inject-firmware.sh ./device-backup/firmware ./rootfs

# 3. 更新 Adreno 650 a650_sqe.fw 至上游 >= v95 版本（切勿覆盖 a650_zap.*！）
curl -fsSL https://git.kernel.org/pub/scm/linux/kernel/git/firmware/linux-firmware.git/plain/qcom/a650_sqe.fw \
  | sudo tee ./rootfs/lib/firmware/qcom/a650_sqe.fw >/dev/null
curl -fsSL https://git.kernel.org/pub/scm/linux/kernel/git/firmware/linux-firmware.git/plain/qcom/a650_gmu.bin \
  | sudo tee ./rootfs/lib/firmware/qcom/a650_gmu.bin >/dev/null

# 4. 复制本仓库实测工具与 systemd 服务（含双灯状态守护、Venus 自动重绑与开机熄屏）
sudo cp -a ./rootfs-overlay/. ./rootfs/
sudo chroot ./rootfs systemctl enable lmi-post-root-rebind.service lmi-led-statusd.service lmi-headless-indicator.service

# 5. 确保 /etc/fstab 使用 LABEL=ubuntu-rootfs（initramfs 默认扫描标签）
echo 'LABEL=ubuntu-rootfs / ext4 defaults,noatime 0 1' | sudo tee ./rootfs/etc/fstab >/dev/null

# 6. （强烈建议）注入你自己的 SSH 公钥，禁止上传私钥
sudo mkdir -p ./rootfs/root/.ssh ./rootfs/home/alarm/.ssh
sudo cp ~/.ssh/id_ed25519.pub ./rootfs/root/.ssh/authorized_keys
sudo cp ~/.ssh/id_ed25519.pub ./rootfs/home/alarm/.ssh/authorized_keys
sudo chmod 700 ./rootfs/root/.ssh ./rootfs/home/alarm/.ssh
sudo chmod 600 ./rootfs/root/.ssh/authorized_keys ./rootfs/home/alarm/.ssh/authorized_keys

# 7. 可选：按需安装 openssh / networkmanager / sudo / zram-generator / mesa / vulkan-freedreno
#    并从上游 ccc007ccc/sm8250-xiaomi-lmi-rootfs 安装 lmi-power 限充与按键守护进程

# 8. 打包待刷入 tarball
sudo tar --numeric-owner -czpf ./arch-lmi-rootfs-ready.tar.gz -C ./rootfs .
```

> 提示：若你也希望在早期阶段（`t=0.68s` 挂载 rootfs 前）就从 initramfs 直接加载蓝牙 `qca/htbtfw20.tlv`、`htnv20.bin` 或 GPU `a650_*` 固件，请参考下方「路线 2」将自己提取的固件放入 `sm8250-xiaomi-lmi-initramfs/local/firmware/` 后重新构建 initramfs 并打包。

### 步骤 4：刷入 rootfs 到 `/dev/block/sda34`（警告：会清空用户数据！）

```bash
# 手机处于 TWRP，adb 可用
adb shell "mkfs.ext4 -F -L ubuntu-rootfs /dev/block/sda34 && mkdir -p /mnt/linuxroot && mount -t ext4 /dev/block/sda34 /mnt/linuxroot"
adb push ./arch-lmi-rootfs-ready.tar.gz /mnt/linuxroot/arch-lmi-rootfs-ready.tar.gz
adb shell "cd /mnt/linuxroot && tar --numeric-owner -xpf arch-lmi-rootfs-ready.tar.gz && rm -f arch-lmi-rootfs-ready.tar.gz && ls -la etc/os-release sbin/init && sync && cd / && umount /mnt/linuxroot"
```

### 步骤 5：刷入 `boot-mainline-direct-clean.img` 到 **`recovery` 分区** 并启动

```bash
adb reboot bootloader
# 确认处于 fastboot 模式
fastboot devices
fastboot flash recovery ./boot-mainline-direct-clean.img
fastboot reboot recovery
```

约 8 秒后屏幕将点亮进入 Arch Linux ARM 登录界面！

### 步骤 6：首次登录与在线扩容

- **USB 串口登录**（Mac/Linux）：
  ```bash
  screen /dev/cu.usbmodem* 115200   # macOS
  # 或 Linux: screen /dev/ttyACM0 115200
  ```
- **USB 网卡 SSH 登录**：在电脑端将新识别的 USB NCM 网卡设为静态 IP `172.16.42.2/24`，然后：
  ```bash
  ssh alarm@172.16.42.1   # Arch Linux ARM 官方默认密码 alarm，登录后请立即修改！
  ```
- **在线扩容 `/dev/sda34`**（如使用 ext4 镜像方式刷入）：
  ```bash
  sudo resize2fs /dev/sda34
  df -h /
  ```
- **连接 Wi-Fi 6**（`lmi-post-root-rebind.service` 已自动重绑 `wlan0`）：
  ```bash
  nmcli device wifi list
  sudo nmcli device wifi connect "<你的SSID>" password "<你的密码>"
  ```

---

## 6. 实用工具使用指南

### 双升降摄像头呼吸灯：`lmi-led` 与 `lmi-led-statusd.service`
`lmi-led` 会自动扫描所有 `/dev/i2c-*` 总线并同时控制两颗 `AW2015`（`/dev/i2c-9` 与 `/dev/i2c-16` @ `0x64`），也可通过 `--dev` 单独指定：
```bash
sudo lmi-led status                          # 同时查看两颗 AW2015 寄存器状态
sudo lmi-led breathe white 90                # 双灯白色呼吸
sudo lmi-led --dev /dev/i2c-9 on cyan 80     # 单独控制 1 号灯青色常亮
sudo lmi-led off                             # 关闭双灯
```
`lmi-led-statusd.service` 启用后自动按电源状态管理双灯：
- **插电且电量 > 15%**：白色呼吸
- **拔电且电量 > 20%**：黄色呼吸
- **低电量（拔电 ≤ 20% 或任意状态 ≤ 15%）**：红灯常亮

### Qualcomm Venus 硬件视频编解码与 PipeWire 音频
开机后 `lmi-post-root-rebind.service` 会自动绑定 `aa00000.video-codec`：
```bash
v4l2-ctl --list-devices          # 可见 qcom-venus-encoder (/dev/video15) 与 qcom-venus-decoder (/dev/video16)
wpctl status                     # PipeWire 可见 lmi_speaker / lmi_earpiece / lmi_virtual_speaker / lmi_bottom_mic / lmi_top_mic / lmi_stereo_mic
```

### 实时功耗与温度：`lmi-watt`
```bash
lmi-watt
# 输出示例：
# 电量: 75% (Not charging, 策略: inhibit-charge)
# 电池: 4.020 V  +0.0 mA  (+0.00 W, 负=放电/正=充电)
# USB : 5.012 V  420.5 mA  (整机输入约 2.11 W, VPH=4.035 V)
# 温度: CPU 38.4°C | 电池 31.2°C | PMIC 36.8°C
```

### 电池限充与屏幕背光：`lmi-power`（来自上游 `sm8250-xiaomi-lmi-rootfs`）
```bash
sudo lmi-power backlight off     # 关闭屏幕背光（配合 lmi-led-statusd 作为无头小主机）
sudo lmi-power backlight on
```
> `lmi-headless-indicator.service` 现在仅负责开机熄屏（`lmi-power backlight off`），双灯由 `lmi-led-statusd.service` 独立托管。如希望保留亮屏，执行 `sudo systemctl disable lmi-headless-indicator.service`。

---

## 7. 回滚到原厂 Android / TWRP

由于只修改了 `recovery` 与 `userdata`（`sda34`），`boot` 分区完全保留：
- 关机后按住 **音量下 + 电源键** 进入 bootloader `fastboot`
- 刷回你自己备份的原厂 `recovery`（或 TWRP）：
  ```bash
  fastboot flash recovery ./device-backup/stock-recovery.img
  # 若需完全还原 Android 启动镜像：
  fastboot flash boot ./device-backup/stock-boot.img
  fastboot reboot
  ```

---

## 8. 路线 2（从零自编）：完整复现构建流程

> 推荐在 **ARM64 Linux**（例如 Apple Silicon Mac 上用 Lima 起的 Ubuntu 24.04 ARM64 VM）原生 `ext4` 文件系统上构建。**切勿在 macOS APFS 上直接检出 Linux 内核源码**，APFS 默认大小写不敏感会导致 `netfilter` 12 组同名大小写文件互相覆盖！

### 1. 安装编译依赖（Ubuntu 24.04）
```bash
sudo apt update && sudo apt install -y \
  clang lld llvm gcc bc bison flex libssl-dev libelf-dev cpio \
  fakeroot busybox-static git python3 device-tree-compiler e2fsprogs \
  android-sdk-libsparse-utils mkbootimg
```

### 2. 拉取上游仓库并应用本仓库补丁
```bash
git clone --depth 1 https://github.com/ccc007ccc/linux-sm8250-xiaomi-lmi.git
git clone https://github.com/ccc007ccc/sm8250-xiaomi-lmi-initramfs.git
git clone https://github.com/ccc007ccc/sm8250-xiaomi-lmi-boot.git
git clone https://github.com/ccc007ccc/sm8250-xiaomi-lmi-rootfs.git

# 应用 6GB 内存表 + 移除 ttyGS0 mask + i2c9/i2c16 + pm8150l_flash 补丁
git -C linux-sm8250-xiaomi-lmi apply /path/to/redmi-k30pro-arch-linux/patches/sm8250-xiaomi-lmi-6gb-led.patch

# 应用 ACM+NCM 复合 USB gadget + getty/usb0 服务补丁
git -C sm8250-xiaomi-lmi-initramfs apply /path/to/redmi-k30pro-arch-linux/patches/initramfs-acm-ncm-getty.patch
```

### 3. 构建 initramfs
- 若想打**纯净无闭源固件**镜像：保持 `sm8250-xiaomi-lmi-initramfs/local/firmware/` 为空。
- 若想把**自己提取的固件**内置进 initramfs（实现 0.68s GPU & 蓝牙早期加载）：将 `qca/{htbtfw20.tlv,htnv20.bin}`、`qcom/sm8250/xiaomi/lmi/a650_zap.*` 以及上游 `qcom/{a650_sqe.fw,a650_gmu.bin}` 放入 `local/firmware/`。

```bash
cd sm8250-xiaomi-lmi-initramfs
LMI_CAMERA_UVC=0 BTMGMT_CC=/usr/bin/gcc CPIO=/usr/bin/cpio \
  ./scripts/build-initramfs.sh ./out
CPIO=/usr/bin/cpio ./scripts/check-initramfs.sh ./out/initramfs-sm8250-xiaomi-lmi.cpio.gz
cd ..
```

### 4. 配置并编译精简主线内核
修改 `linux-sm8250-xiaomi-lmi/lmi/configs/m1.config` 中的 `CONFIG_INITRAMFS_SOURCE` 指向刚生成的 `initramfs-sm8250-xiaomi-lmi.cpio.gz` 绝对路径，然后：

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

### 5. 打包直启镜像
```bash
./scripts/pack-boot-direct.sh \
  out-slim/arch/arm64/boot/Image.gz \
  out-slim/arch/arm64/boot/dts/qcom/sm8250-xiaomi-lmi.dtb \
  sm8250-xiaomi-lmi-initramfs/out/initramfs-sm8250-xiaomi-lmi.cpio.gz \
  boot-mainline-direct.img
```

---

## 9. 致谢与参考

- [`ccc007ccc/linux-sm8250-xiaomi-lmi`](https://github.com/ccc007ccc/linux-sm8250-xiaomi-lmi) — `lmi` 主线 Linux 内核、DTS、initramfs 与 `lmi-power` 生态
- [`ccc007ccc/sm8250-xiaomi-lmi-initramfs`](https://github.com/ccc007ccc/sm8250-xiaomi-lmi-initramfs)
- [`ccc007ccc/sm8250-xiaomi-lmi-boot`](https://github.com/ccc007ccc/sm8250-xiaomi-lmi-boot)
- [`ccc007ccc/sm8250-xiaomi-lmi-rootfs`](https://github.com/ccc007ccc/sm8250-xiaomi-lmi-rootfs)
- [`iurd/lmi-postmarketos`](https://github.com/iurd/lmi-postmarketos) — HyperOS 3 `lmi` 标准主线直启及 `recovery` 分区放行方案参考
- [Arch Linux ARM](https://archlinuxarm.org/) 与 Linux mainline 社区

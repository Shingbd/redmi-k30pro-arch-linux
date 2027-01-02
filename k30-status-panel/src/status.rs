use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct ServiceState {
    pub name: &'static str,
    pub label: &'static str,
    pub active: bool,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub clock: String,
    pub date: String,
    pub hostname: String,
    pub uptime: String,
    pub battery_pct: Option<u8>,
    pub battery_status: String,
    pub charging_label: String,
    pub battery_temp_c: Option<f32>,
    pub cpu_temp_c: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub pmic_temp_c: Option<f32>,
    pub voltage_v: Option<f32>,
    pub current_ma: Option<f32>,
    pub charger_online: bool,
    pub charge_behaviour: String,
    pub input_limit_ma: Option<f32>,
    pub wifi_ssid: String,
    pub wifi_ip: String,
    pub tailscale_ip: String,
    pub tailscale_online: bool,
    pub usb0_ip: String,
    pub usb0_up: bool,
    pub services: Vec<ServiceState>,
    pub root_used_gb: f32,
    pub root_total_gb: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub swap_used_gb: f32,
    pub swap_total_gb: f32,
    pub health: String,
    pub health_ok: bool,
    pub collected_at: Instant,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            clock: "--:--".into(),
            date: String::new(),
            hostname: hostname(),
            uptime: "—".into(),
            battery_pct: None,
            battery_status: "读取中".into(),
            charging_label: "—".into(),
            battery_temp_c: None,
            cpu_temp_c: None,
            gpu_temp_c: None,
            pmic_temp_c: None,
            voltage_v: None,
            current_ma: None,
            charger_online: false,
            charge_behaviour: "—".into(),
            input_limit_ma: None,
            wifi_ssid: "—".into(),
            wifi_ip: "—".into(),
            tailscale_ip: "—".into(),
            tailscale_online: false,
            usb0_ip: "—".into(),
            usb0_up: false,
            services: Vec::new(),
            root_used_gb: 0.0,
            root_total_gb: 0.0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            swap_used_gb: 0.0,
            swap_total_gb: 0.0,
            health: "正在采集".into(),
            health_ok: true,
            collected_at: Instant::now(),
        }
    }
}

pub struct Collector {
    inner: Arc<Mutex<Arc<Snapshot>>>,
    gen: Arc<std::sync::atomic::AtomicU64>,
}

impl Collector {
    pub fn start(waker: cpui::Waker, screen_on: Arc<AtomicBool>) -> Self {
        let inner = Arc::new(Mutex::new(Arc::new(collect())));
        let gen = Arc::new(std::sync::atomic::AtomicU64::new(1));
        let shared = Arc::clone(&inner);
        let shared_gen = Arc::clone(&gen);
        thread::Builder::new()
            .name("status-collect".into())
            .spawn(move || loop {
                let on = screen_on.load(Ordering::Relaxed);
                thread::sleep(Duration::from_secs(if on { 2 } else { 8 }));
                let snap = collect();
                let changed = shared
                    .lock()
                    .map(|guard| !same_view(&guard, &snap))
                    .unwrap_or(true);
                if changed {
                    if let Ok(mut guard) = shared.lock() {
                        *guard = Arc::new(snap);
                    }
                    shared_gen.fetch_add(1, Ordering::Relaxed);
                    if screen_on.load(Ordering::Relaxed) {
                        waker.wake();
                    }
                }
            })
            .expect("status thread");
        Self { inner, gen }
    }

    pub fn generation(&self) -> u64 {
        self.gen.load(Ordering::Relaxed)
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.inner
            .lock()
            .map(|g| Arc::clone(&g))
            .unwrap_or_else(|_| Arc::new(Snapshot::default()))
    }
}

fn same_view(before: &Snapshot, after: &Snapshot) -> bool {
    before.clock == after.clock
        && before.date == after.date
        && before.hostname == after.hostname
        && before.uptime == after.uptime
        && before.battery_pct == after.battery_pct
        && before.battery_status == after.battery_status
        && before.charging_label == after.charging_label
        && before.battery_temp_c == after.battery_temp_c
        && before.cpu_temp_c == after.cpu_temp_c
        && before.gpu_temp_c == after.gpu_temp_c
        && before.pmic_temp_c == after.pmic_temp_c
        && before.voltage_v == after.voltage_v
        && before.current_ma == after.current_ma
        && before.charger_online == after.charger_online
        && before.charge_behaviour == after.charge_behaviour
        && before.input_limit_ma == after.input_limit_ma
        && before.wifi_ssid == after.wifi_ssid
        && before.wifi_ip == after.wifi_ip
        && before.tailscale_ip == after.tailscale_ip
        && before.tailscale_online == after.tailscale_online
        && before.usb0_ip == after.usb0_ip
        && before.usb0_up == after.usb0_up
        && before.services == after.services
        && before.root_used_gb == after.root_used_gb
        && before.root_total_gb == after.root_total_gb
        && before.ram_used_gb == after.ram_used_gb
        && before.ram_total_gb == after.ram_total_gb
        && before.swap_used_gb == after.swap_used_gb
        && before.swap_total_gb == after.swap_total_gb
        && before.health == after.health
        && before.health_ok == after.health_ok
}

pub fn collect() -> Snapshot {
    let mut snap = Snapshot::default();
    let now = chrono_like_now();
    snap.clock = now.0;
    snap.date = now.1;
    snap.hostname = hostname();
    snap.uptime = read_uptime();

    snap.battery_pct = read_u8("/sys/class/power_supply/qcom-battery/capacity");
    snap.battery_status = read_trim("/sys/class/power_supply/qcom-battery/status")
        .unwrap_or_else(|| "未知".into());
    snap.battery_temp_c = read_i32("/sys/class/power_supply/qcom-battery/temp").map(|v| v as f32 / 10.0);
    snap.voltage_v = read_i64("/sys/class/power_supply/qcom-battery/voltage_now")
        .map(|v| v as f32 / 1_000_000.0);
    snap.current_ma = read_i64("/sys/class/power_supply/qcom-battery/current_now")
        .map(|v| v as f32 / 1000.0);
    snap.charger_online = read_trim("/sys/class/power_supply/pm8150b-charger/online")
        .as_deref()
        == Some("1");

    snap.charge_behaviour = read_trim("/sys/class/power_supply/pm8150b-charger/charge_behaviour")
        .map(|raw| active_charge_behaviour(&raw))
        .unwrap_or_else(|| "—".into());
    snap.input_limit_ma = read_i64("/sys/class/power_supply/pm8150b-charger/current_max")
        .map(|ua| ua as f32 / 1000.0);
    snap.charging_label = charging_label(
        &snap.battery_status,
        snap.charger_online,
        &snap.charge_behaviour,
    );

    snap.cpu_temp_c = max_temp_matching("cpu");
    snap.gpu_temp_c = max_temp_matching("gpu");
    snap.pmic_temp_c = max_temp_matching("pm8150");

    let addrs = iface_addrs();
    snap.wifi_ip = addrs
        .get("wlp1s0")
        .cloned()
        .unwrap_or_else(|| "未连接".into());
    snap.wifi_ssid = wifi_ssid().unwrap_or_else(|| {
        if snap.wifi_ip == "未连接" {
            "未连接".into()
        } else {
            "已连接".into()
        }
    });
    snap.tailscale_ip = addrs
        .get("tailscale0")
        .cloned()
        .unwrap_or_else(|| "—".into());
    snap.tailscale_online = tailscale_online();
    snap.usb0_up = iface_up("usb0");
    snap.usb0_ip = addrs.get("usb0").cloned().unwrap_or_else(|| {
        if snap.usb0_up {
            "无地址".into()
        } else {
            "未出现".into()
        }
    });

    snap.services = collect_services();
    let (used, total) = root_usage();
    snap.root_used_gb = used;
    snap.root_total_gb = total;
    let mem = meminfo();
    snap.ram_used_gb = mem.0;
    snap.ram_total_gb = mem.1;
    snap.swap_used_gb = mem.2;
    snap.swap_total_gb = mem.3;

    let down: Vec<_> = snap
        .services
        .iter()
        .filter(|s| !s.active)
        .map(|s| s.label)
        .collect();
    let hot = snap.cpu_temp_c.unwrap_or(0.0) >= 75.0
        || snap.battery_temp_c.unwrap_or(0.0) >= 45.0;
    let low = snap.battery_pct.unwrap_or(100) <= 15;
    snap.health_ok = down.is_empty() && !hot && !low;
    snap.health = if !down.is_empty() {
        format!("{} 项服务异常", down.len())
    } else if hot {
        "温度偏高".into()
    } else if low {
        "电量偏低".into()
    } else {
        "运行正常".into()
    };
    snap.collected_at = Instant::now();
    snap
}

fn charging_label(status: &str, online: bool, behaviour: &str) -> String {
    if behaviour.contains("inhibit") {
        return "旁路供电".into();
    }
    match status {
        "Charging" => "充电中".into(),
        "Discharging" => "放电中".into(),
        "Full" => "已充满".into(),
        "Not charging" if online => "已接入电源".into(),
        "Not charging" => "未充电".into(),
        other if !other.is_empty() => other.to_string(),
        _ => "未知".into(),
    }
}

fn collect_services() -> Vec<ServiceState> {
    let system = [
        ("sshd", "SSH"),
        ("tailscaled", "Tailscale"),
        ("NetworkManager", "网络管理"),
        ("lmi-powerd", "电源策略"),
        ("lmi-reverse-ssh", "反向 SSH"),
        ("lmi-net-watchdog.timer", "网络看门狗"),
        ("lmi-disk-guard.timer", "磁盘守卫"),
        ("lmi-acm-getty", "USB 串口"),
    ];
    let user = [("orca-serve", "Orca"), ("tern-remote", "Tern")];
    let system_names: Vec<&str> = system.iter().map(|(name, _)| *name).collect();
    let user_names: Vec<&str> = user.iter().map(|(name, _)| *name).collect();
    let system_state = unit_states(&system_names, false);
    let user_state = unit_states(&user_names, true);
    let mut out = Vec::new();
    for (i, (name, label)) in system.iter().enumerate() {
        let (active, detail) = system_state
            .get(i)
            .cloned()
            .unwrap_or((false, "无法查询".into()));
        out.push(ServiceState {
            name,
            label,
            active,
            detail,
        });
    }
    for (i, (name, label)) in user.iter().enumerate() {
        let (active, detail) = user_state
            .get(i)
            .cloned()
            .unwrap_or((false, "无法查询".into()));
        out.push(ServiceState {
            name,
            label,
            active,
            detail,
        });
    }
    out
}

fn unit_states(names: &[&str], user: bool) -> Vec<(bool, String)> {
    let mut cmd = Command::new("systemctl");
    if user {
        cmd.arg("--user");
    }
    cmd.arg("is-active");
    cmd.args(names);
    cmd.stdin(Stdio::null());
    let lines = match cmd.output() {
        Ok(out) => String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|line| line.trim().to_string())
            .collect::<Vec<_>>(),
        Err(_) => Vec::new(),
    };
    names
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let text = lines.get(i).cloned().unwrap_or_else(|| "无法查询".into());
            let active = text == "active";
            let detail = if text.is_empty() { "unknown".into() } else { text };
            (active, detail)
        })
        .collect()
}

fn active_charge_behaviour(raw: &str) -> String {
    for token in raw.split_whitespace() {
        if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            return inner.to_string();
        }
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        "—".into()
    } else {
        trimmed.to_string()
    }
}

fn wifi_ssid() -> Option<String> {
    let output = Command::new("iw")
        .args(["dev", "wlp1s0", "link"])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let line = line.trim();
        if let Some(ssid) = line.strip_prefix("SSID: ") {
            let decoded = decode_iw_ssid(ssid);
            if !decoded.is_empty() {
                return Some(decoded);
            }
        }
    }
    None
}

fn decode_iw_ssid(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 3 < bytes.len() && bytes[i + 1] == b'x' {
            if let Ok(value) = u8::from_str_radix(&raw[i + 2..i + 4], 16) {
                out.push(value);
                i += 4;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn tailscale_online() -> bool {
    let output = Command::new("tailscale")
        .args(["status", "--json", "--peers=false"])
        .stdin(Stdio::null())
        .output();
    match output {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            text.contains("\"BackendState\": \"Running\"")
                || text.contains("\"BackendState\":\"Running\"")
        }
        _ => iface_up("tailscale0") && iface_ipv4("tailscale0").is_some(),
    }
}

fn hostname() -> String {
    fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "k30pro-arch".into())
}

fn read_uptime() -> String {
    let raw = fs::read_to_string("/proc/uptime").unwrap_or_default();
    let secs = raw
        .split_whitespace()
        .next()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0) as u64;
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{days} 天 {hours} 小时")
    } else if hours > 0 {
        format!("{hours} 小时 {mins} 分")
    } else {
        format!("{mins} 分钟")
    }
}

fn chrono_like_now() -> (String, String) {
    unsafe {
        let mut ts: libc::time_t = 0;
        libc::time(&mut ts);
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&ts, &mut tm);
        let clock = format!("{:02}:{:02}", tm.tm_hour, tm.tm_min);
        let date = format!(
            "{}月{}日 周{}",
            tm.tm_mon + 1,
            tm.tm_mday,
            ["日", "一", "二", "三", "四", "五", "六"][tm.tm_wday as usize]
        );
        (clock, date)
    }
}

fn max_temp_matching(needle: &str) -> Option<f32> {
    let mut best: Option<f32> = None;
    let dir = fs::read_dir("/sys/class/thermal").ok()?;
    for entry in dir.flatten() {
        let path = entry.path();
        let kind = read_trim(path.join("type")).unwrap_or_default();
        if kind.contains(needle) {
            if let Some(milli) = read_i32(path.join("temp")) {
                let c = milli as f32 / 1000.0;
                best = Some(best.map(|b| b.max(c)).unwrap_or(c));
            }
        }
    }
    best
}

fn iface_up(name: &str) -> bool {
    read_trim(format!("/sys/class/net/{name}/operstate"))
        .map(|s| s == "up" || s == "unknown")
        .unwrap_or(false)
}

fn iface_addrs() -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let output = Command::new("ip")
        .args(["-4", "-br", "addr"])
        .stdin(Stdio::null())
        .output();
    let Ok(output) = output else {
        return map;
    };
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else {
            continue;
        };
        if let Some(tok) = parts.find(|tok| tok.contains('.') && tok.contains('/')) {
            map.insert(
                name.to_string(),
                tok.split('/').next().unwrap_or(tok).to_string(),
            );
        }
    }
    map
}

fn iface_ipv4(name: &str) -> Option<String> {
    iface_addrs().get(name).cloned()
}

fn root_usage() -> (f32, f32) {
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(b"/\0".as_ptr() as *const _, &mut s) != 0 {
            return (0.0, 0.0);
        }
        let total = s.f_blocks as f64 * s.f_frsize as f64;
        let free = s.f_bavail as f64 * s.f_frsize as f64;
        let used = (total - free).max(0.0);
        (
            (used / 1_000_000_000.0) as f32,
            (total / 1_000_000_000.0) as f32,
        )
    }
}

fn meminfo() -> (f32, f32, f32, f32) {
    let text = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let mut total = 0.0;
    let mut avail = 0.0;
    let mut swap_total = 0.0;
    let mut swap_free = 0.0;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let key = parts.next().unwrap_or("");
        let val = parts
            .next()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.0)
            / 1_048_576.0;
        match key {
            "MemTotal:" => total = val,
            "MemAvailable:" => avail = val,
            "SwapTotal:" => swap_total = val,
            "SwapFree:" => swap_free = val,
            _ => {}
        }
    }
    (
        (total - avail).max(0.0),
        total,
        (swap_total - swap_free).max(0.0),
        swap_total,
    )
}

fn read_trim(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn read_u8(path: &str) -> Option<u8> {
    read_trim(path)?.parse().ok()
}

fn read_i32(path: impl AsRef<Path>) -> Option<i32> {
    read_trim(path)?.parse().ok()
}

fn read_i64(path: &str) -> Option<i64> {
    read_trim(path)?.parse().ok()
}

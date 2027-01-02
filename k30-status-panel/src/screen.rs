use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Idle time with no touch before the status panel blanks.
pub const IDLE_OFF: Duration = Duration::from_secs(30);

const DSI_DPMS: &str = "/sys/class/drm/card0-DSI-1/dpms";

pub struct Screen {
    off: AtomicBool,
    /// True while the panel should stay lit. Shared with the collector.
    awake: Arc<AtomicBool>,
    last: Mutex<Instant>,
    off_since: Mutex<Option<Instant>>,
}

impl Screen {
    pub fn new() -> Arc<Self> {
        let screen = Arc::new(Self {
            off: AtomicBool::new(false),
            awake: Arc::new(AtomicBool::new(true)),
            last: Mutex::new(Instant::now()),
            off_since: Mutex::new(None),
        });
        // A previous DPMS-off leaves the ft3518 silent. Bring the output back
        // so touch can scan, but stay blank if the panel was already off.
        if dpms_is_off() {
            screen.turn_off();
        } else {
            screen.turn_on();
        }
        screen
    }

    pub fn awake_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.awake)
    }

    pub fn is_off(&self) -> bool {
        self.off.load(Ordering::Relaxed)
    }

    pub fn note_activity(&self) {
        if let Ok(mut last) = self.last.lock() {
            *last = Instant::now();
        }
    }

    pub fn idle_for(&self) -> Duration {
        self.last
            .lock()
            .map(|last| last.elapsed())
            .unwrap_or(Duration::ZERO)
    }

    pub fn turn_off(&self) {
        if self.off.swap(true, Ordering::Relaxed) {
            return;
        }
        self.awake.store(false, Ordering::Relaxed);
        if let Ok(mut since) = self.off_since.lock() {
            *since = Some(Instant::now());
        }
        // DPMS off disables the DSI connector. The ft3518 then stops scanning,
        // so a tap raises neither an evdev event nor a new interrupt.
        // Keep the output powered and let the UI draw a black frame.
        // Do not write the backlight register.
        set_dpms(true);
    }

    pub fn turn_on(&self) {
        self.note_activity();
        self.off.store(false, Ordering::Relaxed);
        self.awake.store(true, Ordering::Relaxed);
        if let Ok(mut since) = self.off_since.lock() {
            *since = None;
        }
        set_dpms(true);
    }

    fn blank_settled(&self) -> bool {
        self.off_since
            .lock()
            .ok()
            .and_then(|since| *since)
            .is_some_and(|since| since.elapsed() >= Duration::from_millis(1500))
    }

    pub fn start_touch_watch(self: &Arc<Self>, waker: cpui::Waker) {
        let screen = Arc::clone(self);
        let irq_screen = Arc::clone(self);
        let irq_waker = waker.clone();
        thread::Builder::new()
            .name("touch-wake".into())
            .spawn(move || watch_touch(screen, waker))
            .expect("touch wake thread");
        thread::Builder::new()
            .name("touch-irq".into())
            .spawn(move || watch_touch_irq(irq_screen, irq_waker))
            .expect("touch irq thread");
    }

    /// Wakes the UI when the idle timeout is due, so the panel does not redraw every second.
    pub fn start_idle_watch(self: &Arc<Self>, waker: cpui::Waker) {
        let screen = Arc::clone(self);
        thread::Builder::new()
            .name("idle-watch".into())
            .spawn(move || loop {
                thread::sleep(Duration::from_millis(250));
                if !screen.is_off() && screen.idle_for() >= IDLE_OFF {
                    waker.wake();
                }
            })
            .expect("idle watch thread");
    }
}

fn set_dpms(on: bool) {
    let dpms = if on { "on" } else { "off" };
    let _ = Command::new("swaymsg")
        .args(["output", "DSI-1", "dpms", dpms])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn dpms_is_off() -> bool {
    fs::read_to_string(DSI_DPMS)
        .map(|state| state.trim() == "Off")
        .unwrap_or(false)
}

/// Backup wake path if a blanked tap raises the ft3518 interrupt.
/// The idle blank keeps DSI powered so that interrupt can still arrive.
fn watch_touch_irq(screen: Arc<Screen>, waker: cpui::Waker) {
    let mut seen = touch_irq_count();
    loop {
        thread::sleep(Duration::from_millis(40));
        let now = touch_irq_count();
        if !screen.is_off() {
            seen = now;
            continue;
        }
        if !screen.blank_settled() {
            seen = now;
            continue;
        }
        if now > seen {
            screen.turn_on();
            waker.wake();
        }
        seen = now;
    }
}

fn touch_irq_count() -> u64 {
    let Ok(text) = fs::read_to_string("/proc/interrupts") else {
        return 0;
    };
    for line in text.lines() {
        if !line.contains("ft3518") {
            continue;
        }
        return line
            .split_whitespace()
            .skip(1)
            .take(8)
            .filter_map(|part| part.parse::<u64>().ok())
            .sum();
    }
    0
}

fn watch_touch(screen: Arc<Screen>, waker: cpui::Waker) {
    let Some(path) = touch_path() else {
        return;
    };
    let Ok(file) = fs::OpenOptions::new().read(true).open(path) else {
        return;
    };
    use std::os::fd::AsRawFd;
    let fd = file.as_raw_fd();
    let mut buf = [0u8; 24 * 16];
    loop {
        let n = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut _, buf.len()) };
        if n <= 0 {
            thread::sleep(Duration::from_millis(200));
            continue;
        }
        screen.note_activity();
        if screen.is_off() {
            screen.turn_on();
            waker.wake();
        }
    }
}

fn touch_path() -> Option<PathBuf> {
    let dir = fs::read_dir("/sys/class/input").ok()?;
    for entry in dir.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("event") {
            continue;
        }
        let label = fs::read_to_string(entry.path().join("device/name")).unwrap_or_default();
        if label.contains("ft5x06") {
            return Some(PathBuf::from("/dev/input").join(name.as_ref()));
        }
    }
    None
}

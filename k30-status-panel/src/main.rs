mod screen;
mod status;
mod theme;

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use cpui::{
    App, Appearance, Color, FontSet, FontSpec, Options, TextScale, Ui,
};

use crate::screen::{Screen, IDLE_OFF};
use crate::status::{Collector, Snapshot};
use crate::theme::{daylight, night_flight};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Overview,
    Power,
    Network,
    Services,
    Storage,
}

struct Panel {
    page: Page,
    dark: bool,
    live: bool,
    collector: Option<Collector>,
    screen: Option<Arc<Screen>>,
    snap: Arc<Snapshot>,
    snap_gen: u64,
    swipe_from: Option<(f32, f32)>,
    drag_x: f32,
    page_anim: Option<PageAnim>,
}

struct PageAnim {
    from: f32,
    to: f32,
    started: std::time::Instant,
    then_page: Option<Page>,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            page: page_from_env(),
            dark: load_dark(),
            live: true,
            collector: None,
            screen: None,
            snap: Arc::new(status::collect()),
            snap_gen: 0,
            swipe_from: None,
            drag_x: 0.0,
            page_anim: None,
        }
    }
}

impl App for Panel {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if self.live && self.screen.is_none() {
            let screen = Screen::new();
            screen.start_touch_watch(ui.waker());
            screen.start_idle_watch(ui.waker());
            self.collector = Some(Collector::start(ui.waker(), screen.awake_flag()));
            self.screen = Some(screen);
        }
        if !self.live {
            self.draw_panel(ui);
            return;
        }
        let screen = Arc::clone(self.screen.as_ref().expect("screen"));
        let input = ui.input();
        if input.down || input.pressed || input.released {
            screen.note_activity();
            if screen.is_off() {
                screen.turn_on();
            }
        }
        if screen.is_off() {
            ui.column()
                .fill()
                .bg(Color::hex(0x000000))
                .children(|_| {});
            return;
        }
        if screen.idle_for() >= IDLE_OFF {
            screen.turn_off();
            ui.column()
                .fill()
                .bg(Color::hex(0x000000))
                .children(|_| {});
            return;
        }
        if let Some(collector) = &self.collector {
            let gen = collector.generation();
            if gen != self.snap_gen {
                self.snap = collector.snapshot();
                self.snap_gen = gen;
            }
        }
        // Clock text changes once a minute. Idle-off is woken by the idle thread.
        ui.request_repaint_after(Duration::from_secs(30));
        self.handle_swipe(ui);
        self.step_page_anim(ui);
        self.draw_panel(ui);
    }
}

impl Panel {
    fn draw_panel(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        ui.column().fill().bg(t.background).children(|ui| {
            self.top_bar(ui);
            let shift = self.page_shift();
            ui.scroll()
                .w_fill()
                .h_fill()
                .px(14)
                .py(10)
                .gap(10)
                .translate(shift, 0.0)
                .children(|ui| match self.page {
                    Page::Overview => self.page_overview(ui),
                    Page::Power => self.page_power(ui),
                    Page::Network => self.page_network(ui),
                    Page::Services => self.page_services(ui),
                    Page::Storage => self.page_storage(ui),
                });
            self.tab_bar(ui);
            self.status_strip(ui);
        });
    }

    fn page_shift(&self) -> f32 {
        if let Some(anim) = &self.page_anim {
            let t = (anim.started.elapsed().as_secs_f32() / 0.18).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - t).powi(3);
            anim.from + (anim.to - anim.from) * eased
        } else {
            self.drag_x
        }
    }

    fn step_page_anim(&mut self, ui: &mut Ui<'_>) {
        let Some(anim) = &self.page_anim else {
            return;
        };
        if anim.started.elapsed() < Duration::from_millis(180) {
            ui.request_repaint();
            return;
        }
        if let Some(page) = anim.then_page {
            self.page = page;
        }
        self.page_anim = None;
        self.drag_x = 0.0;
    }

    fn handle_swipe(&mut self, ui: &mut Ui<'_>) {
        if self.page_anim.is_some() {
            return;
        }
        let input = ui.input();
        let Some((x, y)) = input.pointer else {
            self.swipe_from = None;
            return;
        };
        // Vertical travel stays with the scroll area. A sideways drag moves the page with the finger.
        if input.down {
            let (sx, sy) = *self.swipe_from.get_or_insert((x, y));
            let dx = x - sx;
            let dy = y - sy;
            if dx.abs() > 12.0 && dx.abs() > dy.abs() * 1.2 {
                self.drag_x = dx;
            }
            return;
        }
        if input.released {
            if let Some((sx, sy)) = self.swipe_from.take() {
                let dx = x - sx;
                let dy = y - sy;
                let sideways = dx.abs() > 64.0 && dx.abs() > dy.abs() * 1.6;
                if sideways {
                    let next = if dx < 0.0 {
                        next_page(self.page)
                    } else {
                        prev_page(self.page)
                    };
                    let incoming = if dx < 0.0 { 432.0 } else { -432.0 };
                    self.page = next;
                    self.drag_x = 0.0;
                    self.page_anim = Some(PageAnim {
                        from: incoming + dx.clamp(-432.0, 432.0),
                        to: 0.0,
                        started: std::time::Instant::now(),
                        then_page: None,
                    });
                    ui.request_repaint();
                } else if self.drag_x != 0.0 {
                    self.page_anim = Some(PageAnim {
                        from: self.drag_x,
                        to: 0.0,
                        started: std::time::Instant::now(),
                        then_page: None,
                    });
                    self.drag_x = 0.0;
                    ui.request_repaint();
                }
            }
            return;
        }
        self.swipe_from = None;
    }

    fn go_page(&mut self, page: Page, ui: &mut Ui<'_>) {
        if page == self.page || self.page_anim.is_some() {
            return;
        }
        let forward = page_index(page) > page_index(self.page);
        self.page = page;
        self.page_anim = Some(PageAnim {
            from: if forward { 432.0 } else { -432.0 },
            to: 0.0,
            started: std::time::Instant::now(),
            then_page: None,
        });
        ui.request_repaint();
    }

    fn top_bar(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        ui.column()
            .w_fill()
            .px(16)
            .pt(14)
            .pb(10)
            .gap(8)
            .bg(t.background)
            .children(|ui| {
                ui.row().w_fill().children(|ui| {
                    ui.column().gap(2).children(|ui| {
                        ui.text(&self.snap.date).muted().text_sm();
                        ui.title(&self.snap.clock).tabular_nums(true);
                    });
                    ui.spacer();
                    ui.column().gap(4).children(|ui| {
                        ui.row().gap(8).children(|ui| {
                            ui.spacer();
                            let pct = self
                                .snap
                                .battery_pct
                                .map(|v| format!("{v}%"))
                                .unwrap_or_else(|| "—".into());
                            ui.text(pct).tabular_nums(true);
                        });
                        ui.row().gap(8).children(|ui| {
                            ui.spacer();
                            ui.text(&self.snap.charging_label).muted().text_sm();
                        });
                    });
                });
                ui.row().w_fill().gap(8).children(|ui| {
                    ui.text(&self.snap.hostname).muted();
                    ui.spacer();
                    if self.snap.health_ok {
                        ui.badge(&self.snap.health).success();
                    } else {
                        ui.badge(&self.snap.health).warning();
                    }
                });
            });
        ui.separator();
    }

    fn page_overview(&mut self, ui: &mut Ui<'_>) {
        metric_card(ui, "电池", &battery_text(&self.snap), &self.snap.charging_label);
        if let Some(pct) = self.snap.battery_pct {
            ui.progress(pct as f64 / 100.0);
        }
        ui.row().w_fill().gap(10).children(|ui| {
            small_metric(
                ui,
                "电池温度",
                &fmt_temp(self.snap.battery_temp_c),
            );
            small_metric(ui, "处理器", &fmt_temp(self.snap.cpu_temp_c));
        });
        info_card(
            ui,
            "本机",
            &[
                ("主机", self.snap.hostname.clone()),
                ("已运行", self.snap.uptime.clone()),
                ("无线网络", self.snap.wifi_ssid.clone()),
                ("地址", self.snap.wifi_ip.clone()),
                (
                    "Tailscale",
                    if self.snap.tailscale_online {
                        format!("{} 在线", self.snap.tailscale_ip)
                    } else {
                        "离线".into()
                    },
                ),
            ],
        );
        let down = self.snap.services.iter().filter(|s| !s.active).count();
        info_card(
            ui,
            "健康摘要",
            &[
                ("状态", self.snap.health.clone()),
                ("服务", format!("{} / {} 正常", self.snap.services.len() - down, self.snap.services.len())),
                (
                    "存储",
                    format!(
                        "{:.1} / {:.1} GB",
                        self.snap.root_used_gb, self.snap.root_total_gb
                    ),
                ),
                (
                    "内存",
                    format!(
                        "{:.1} / {:.1} GB",
                        self.snap.ram_used_gb, self.snap.ram_total_gb
                    ),
                ),
            ],
        );
    }

    fn page_power(&mut self, ui: &mut Ui<'_>) {
        metric_card(
            ui,
            "电量",
            &battery_text(&self.snap),
            &self.snap.charging_label,
        );
        info_card(
            ui,
            "电池",
            &[
                ("状态", battery_status_zh(&self.snap.battery_status)),
                ("电压", fmt_opt(self.snap.voltage_v, "V", 3)),
                ("电流", fmt_opt(self.snap.current_ma, "mA", 1)),
                ("温度", fmt_temp(self.snap.battery_temp_c)),
                (
                    "充电器",
                    if self.snap.charger_online {
                        "已接入".into()
                    } else {
                        "未接入".into()
                    },
                ),
            ],
        );
        info_card(
            ui,
            "充电策略",
            &[
                ("行为", charge_behaviour_zh(&self.snap.charge_behaviour)),
                ("输入限流", fmt_opt(self.snap.input_limit_ma, "mA", 0)),
            ],
        );
        info_card(
            ui,
            "温度",
            &[
                ("处理器", fmt_temp(self.snap.cpu_temp_c)),
                ("图形", fmt_temp(self.snap.gpu_temp_c)),
                ("电源管理", fmt_temp(self.snap.pmic_temp_c)),
                ("电池", fmt_temp(self.snap.battery_temp_c)),
            ],
        );
    }

    fn page_network(&mut self, ui: &mut Ui<'_>) {
        info_card(
            ui,
            "无线网络",
            &[
                ("名称", self.snap.wifi_ssid.clone()),
                ("地址", self.snap.wifi_ip.clone()),
            ],
        );
        info_card(
            ui,
            "Tailscale",
            &[
                (
                    "状态",
                    if self.snap.tailscale_online {
                        "在线".into()
                    } else {
                        "离线".into()
                    },
                ),
                ("地址", self.snap.tailscale_ip.clone()),
            ],
        );
        info_card(
            ui,
            "USB 网络",
            &[
                (
                    "接口",
                    if self.snap.usb0_up {
                        "usb0 已启用".into()
                    } else {
                        "usb0 未出现".into()
                    },
                ),
                ("地址", self.snap.usb0_ip.clone()),
            ],
        );
    }

    fn page_services(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        ui.card().w_fill().children(|ui| {
            ui.heading("系统服务");
            ui.text("只读状态，每两秒刷新。").muted().text_sm();
        });
        for svc in &self.snap.services {
            ui.row()
                .w_fill()
                .px(14)
                .py(10)
                .gap(10)
                .bg(t.surface)
                .rounded(10)
                .children(|ui| {
                    ui.column().gap(1).children(|ui| {
                        ui.text(svc.label);
                        ui.text(svc.name).muted().text_sm();
                    });
                    ui.spacer();
                    if svc.active {
                        ui.badge("运行中").success();
                    } else {
                        ui.badge(svc.detail.clone()).danger();
                    }
                });
        }
        let _ = t;
    }

    fn page_storage(&mut self, ui: &mut Ui<'_>) {
        let root_frac = frac(self.snap.root_used_gb, self.snap.root_total_gb);
        let ram_frac = frac(self.snap.ram_used_gb, self.snap.ram_total_gb);
        let swap_frac = frac(self.snap.swap_used_gb, self.snap.swap_total_gb);
        metric_card(
            ui,
            "根文件系统",
            &format!("{:.0}%", root_frac * 100.0),
            &format!(
                "{:.1} / {:.1} GB",
                self.snap.root_used_gb, self.snap.root_total_gb
            ),
        );
        ui.progress(root_frac as f64);
        metric_card(
            ui,
            "内存",
            &format!("{:.0}%", ram_frac * 100.0),
            &format!(
                "{:.1} / {:.1} GB",
                self.snap.ram_used_gb, self.snap.ram_total_gb
            ),
        );
        ui.progress(ram_frac as f64);
        metric_card(
            ui,
            "交换空间",
            &format!("{:.0}%", swap_frac * 100.0),
            &format!(
                "{:.1} / {:.1} GB",
                self.snap.swap_used_gb, self.snap.swap_total_gb
            ),
        );
        ui.progress(swap_frac as f64);
    }

    fn tab_bar(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        ui.separator();
        ui.row()
            .w_fill()
            .px(8)
            .py(8)
            .gap(6)
            .bg(t.surface)
            .children(|ui| {
                if tab_button(ui, self.page, Page::Overview, "概览") {
                    self.go_page(Page::Overview, ui);
                }
                if tab_button(ui, self.page, Page::Power, "电源") {
                    self.go_page(Page::Power, ui);
                }
                if tab_button(ui, self.page, Page::Network, "网络") {
                    self.go_page(Page::Network, ui);
                }
                if tab_button(ui, self.page, Page::Services, "服务") {
                    self.go_page(Page::Services, ui);
                }
                if tab_button(ui, self.page, Page::Storage, "存储") {
                    self.go_page(Page::Storage, ui);
                }
            });
    }

    fn status_strip(&mut self, ui: &mut Ui<'_>) {
        let t = ui.theme();
        ui.row()
            .w_fill()
            .px(14)
            .py(8)
            .gap(8)
            .bg(t.muted)
            .children(|ui| {
                ui.text("状态面板").muted().text_sm();
                ui.spacer();
                let label = if self.dark { "夜航" } else { "晴昼" };
                if ui.button(label).ghost().clicked() {
                    self.dark = !self.dark;
                    save_dark(self.dark);
                    ui.set_appearance(theme::appearance_for(self.dark));
                }
                ui.text("2 秒刷新").muted().text_sm();
            });
    }
}

fn tab_button(ui: &mut Ui<'_>, page: Page, value: Page, label: &str) -> bool {
    let selected = page == value;
    let button = if selected {
        ui.button(label).primary().w_fill()
    } else {
        ui.button(label).ghost().w_fill()
    };
    button.clicked()
}

fn page_index(page: Page) -> i32 {
    match page {
        Page::Overview => 0,
        Page::Power => 1,
        Page::Network => 2,
        Page::Services => 3,
        Page::Storage => 4,
    }
}

fn metric_card(ui: &mut Ui<'_>, label: &str, value: &str, note: &str) {
    ui.card().w_fill().children(|ui| {
        ui.text(label).muted().text_sm();
        ui.title(value).tabular_nums(true);
        ui.text(note).muted();
    });
}

fn small_metric(ui: &mut Ui<'_>, label: &str, value: &str) {
    ui.card().w_fill().children(|ui| {
        ui.text(label).muted().text_sm();
        ui.heading(value).tabular_nums(true);
    });
}

fn info_card(ui: &mut Ui<'_>, title: &str, rows: &[(&str, String)]) {
    ui.card().w_fill().gap(8).children(|ui| {
        ui.heading(title);
        for (k, v) in rows {
            ui.row().w_fill().gap(12).children(|ui| {
                ui.text(*k).muted();
                ui.spacer();
                ui.text(v);
            });
        }
    });
}

fn battery_text(snap: &Snapshot) -> String {
    snap.battery_pct
        .map(|v| format!("{v}%"))
        .unwrap_or_else(|| "—".into())
}

fn fmt_temp(v: Option<f32>) -> String {
    v.map(|n| format!("{n:.1}°C"))
        .unwrap_or_else(|| "—".into())
}

fn fmt_opt(v: Option<f32>, unit: &str, digits: usize) -> String {
    match v {
        Some(n) => format!("{n:.digits$} {unit}"),
        None => "—".into(),
    }
}

fn battery_status_zh(status: &str) -> String {
    match status {
        "Charging" => "充电中".into(),
        "Discharging" => "放电中".into(),
        "Full" => "已充满".into(),
        "Not charging" => "未充电".into(),
        "Unknown" => "未知".into(),
        other if other.is_empty() => "—".into(),
        other => other.to_string(),
    }
}

fn charge_behaviour_zh(raw: &str) -> String {
    match raw {
        "inhibit-charge" => "抑制充电 / 旁路".into(),
        "auto" => "自动充电".into(),
        other if other.is_empty() || other == "—" => "—".into(),
        other => other.to_string(),
    }
}

fn frac(used: f32, total: f32) -> f32 {
    if total <= 0.0 {
        0.0
    } else {
        (used / total).clamp(0.0, 1.0)
    }
}

fn next_page(page: Page) -> Page {
    match page {
        Page::Overview => Page::Power,
        Page::Power => Page::Network,
        Page::Network => Page::Services,
        Page::Services => Page::Storage,
        Page::Storage => Page::Overview,
    }
}

fn prev_page(page: Page) -> Page {
    match page {
        Page::Overview => Page::Storage,
        Page::Power => Page::Overview,
        Page::Network => Page::Power,
        Page::Services => Page::Network,
        Page::Storage => Page::Services,
    }
}

fn page_from_env() -> Page {
    match std::env::var("K30_PANEL_PAGE").ok().as_deref() {
        Some("power") => Page::Power,
        Some("network") => Page::Network,
        Some("services") => Page::Services,
        Some("storage") => Page::Storage,
        _ => Page::Overview,
    }
}

fn theme_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/shingbd".into());
    PathBuf::from(home).join(".config/k30-status-panel/theme")
}

fn load_dark() -> bool {
    fs::read_to_string(theme_path())
        .map(|s| s.trim() != "daylight")
        .unwrap_or(true)
}

fn save_dark(dark: bool) {
    let path = theme_path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(path, if dark { "night" } else { "daylight" });
}

fn main() -> Result<(), cpui::Error> {
    if std::env::var_os("K30_PANEL_BENCH").is_some() {
        return run_bench();
    }
    let mut fonts = FontSet::default();
    fonts.ui = vec![
        FontSpec::Name("Noto Sans CJK SC".into()),
        FontSpec::Path("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc".into()),
    ];
    fonts.cjk_language = Some("zh-CN".into());

    let dark = load_dark();
    let options = Options::new("K30 状态")
        .fullscreen(true)
        .decorations(false)
        .appearance(theme::appearance_for(dark))
        .themes(daylight(), night_flight())
        .text_scale(TextScale::Fixed(1.0))
        .locale(cpui::Locale::zh_cn())
        .fonts(fonts)
        .app_id("k30-status-panel");

    let _ = Appearance::Dark;
    cpui::run(options, Panel::default())
}

fn run_bench() -> Result<(), cpui::Error> {
    let mut fonts = FontSet::default();
    fonts.ui = vec![
        FontSpec::Name("Noto Sans CJK SC".into()),
        FontSpec::Path("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc".into()),
    ];
    fonts.cjk_language = Some("zh-CN".into());
    let mut target = cpui::Offscreen::with_fonts(432.0, 960.0, 2.5, &fonts)?;
    let mut ctx = cpui::Context::new(night_flight());
    ctx.set_themes(daylight(), night_flight());
    ctx.set_locale(cpui::Locale::zh_cn());
    let mut panel = Panel {
        live: false,
        ..Panel::default()
    };
    let collect_started = std::time::Instant::now();
    let _ = status::collect();
    let collect_ms = collect_started.elapsed().as_secs_f64() * 1000.0;

    for _ in 0..4 {
        ctx.frame(&mut target, &mut panel);
    }
    ctx.profile_frames(true);
    for _ in 0..8 {
        ctx.frame(&mut target, &mut panel);
    }
    let idle = summarize(ctx.frame_times());

    panel.page = Page::Services;
    ctx.frame(&mut target, &mut panel);
    ctx.frame(&mut target, &mut panel);
    let before_scroll = target.snapshot().pixels.clone();
    ctx.profile_frames(true);
    ctx.input.touch = true;
    ctx.input.pointer = Some((216.0, 640.0));
    ctx.input.down = true;
    ctx.frame(&mut target, &mut panel);
    for step in 1..=36 {
        ctx.input.pointer = Some((216.0, 640.0 - step as f32 * 10.0));
        ctx.input.down = true;
        ctx.input.touch = true;
        ctx.input.touch_scroll = true;
        ctx.input.scroll = 10.0;
        ctx.frame(&mut target, &mut panel);
    }
    ctx.input.down = false;
    ctx.input.released = true;
    ctx.input.pointer = Some((216.0, 280.0));
    ctx.frame(&mut target, &mut panel);
    let scroll = summarize(ctx.frame_times());
    let after_scroll = target.snapshot();
    let scroll_changed = after_scroll.pixels != before_scroll;

    ctx.profile_frames(true);
    panel.page = Page::Power;
    for _ in 0..8 {
        ctx.frame(&mut target, &mut panel);
    }
    let page = summarize(ctx.frame_times());

    println!(
        "collect_ms={collect_ms:.1} scroll_changed={scroll_changed} idle_ms={} scroll_ms={} page_ms={}",
        idle, scroll, page
    );
    Ok(())
}

fn summarize(times: &[cpui::FrameTiming]) -> String {
    if times.is_empty() {
        return "none".into();
    }
    let mut totals: Vec<f64> = times
        .iter()
        .map(|t| t.total.as_secs_f64() * 1000.0)
        .collect();
    totals.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let avg = totals.iter().sum::<f64>() / totals.len() as f64;
    let p95 = totals[(totals.len() * 95 / 100).min(totals.len() - 1)];
    let max = totals[totals.len() - 1];
    let layout = times.iter().map(|t| t.layout.as_secs_f64() * 1000.0).sum::<f64>() / times.len() as f64;
    let paint = times.iter().map(|t| t.paint.as_secs_f64() * 1000.0).sum::<f64>() / times.len() as f64;
    format!(
        "avg {avg:.2} p95 {p95:.2} max {max:.2} layout {layout:.2} paint {paint:.2} n {}",
        times.len()
    )
}

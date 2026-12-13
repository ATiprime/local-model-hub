#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::Read;
use std::process::{Child, Command};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui;
use serde_json::json;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const OUT_DIR: &str = r"D:\models\sd-out";
const LLAMA_EXE: &str = r"D:\models\llama.cpp\llama-b13171-vulkan-x64\llama-server.exe";
const LLAMA_MODEL: &str =
    r"D:\models\Llama-3.1-8B-abliterated\meta-llama-3.1-8b-instruct-abliterated.Q4_K_M.gguf";

/// 文本模型清单：名称、体积标签、权重路径、启动参数
struct TextModel {
    name: &'static str,
    size: &'static str,
    path: &'static str,
    extra: &'static [&'static str],
}

const TEXT_MODELS: &[TextModel] = &[
    TextModel {
        name: "Llama 3.1 8B abliterated",
        size: "4.6 GB",
        path: LLAMA_MODEL,
        extra: &["--jinja"],
    },
    TextModel {
        name: "Qwen3 4B abliterated",
        size: "2.3 GB",
        path: r"D:\models\Qwen3-4B-abliterated\mlabonne_Qwen3-4B-abliterated-Q4_K_M.gguf",
        extra: &["--jinja"],
    },
];
const SD_SERVER: &str = r"D:\models\sd.cpp\sd-master-9e2415c-vulkan-x64\sd-server.exe";
const SD_CLI: &str = r"D:\models\sd.cpp\sd-master-9e2415c-vulkan-x64\sd-cli.exe";
const SD_MODEL: &str = r"D:\models\sd-models\sd_turbo-f16-q8_0.gguf";
const WAN_Q4: &str = r"D:\models\wan22\Wan2.2-TI2V-5B-Q4_K_M.gguf";
const WAN_Q8: &str = r"D:\models\wan22\Wan2.2-TI2V-5B-Q8_0.gguf";
const WAN_VAE: &str = r"D:\models\wan22\VAE\Wan2.2_VAE.safetensors";
const WAN_T5: &str = r"D:\models\wan22\umt5\umt5-xxl-encoder-Q4_K_M.gguf";
const FFMPEG: &str =
    r"D:\models\.venv\Lib\site-packages\imageio_ffmpeg\binaries\ffmpeg-win-x86_64-v9.0.2.exe";

const LLM_PORT: u16 = 8080;
const SD_PORT: u16 = 8081;

const BG: egui::Color32 = egui::Color32::from_rgb(13, 14, 17);
const PANEL: egui::Color32 = egui::Color32::from_rgb(20, 21, 25);
const SIDE: egui::Color32 = egui::Color32::from_rgb(16, 17, 20);
const LINE: egui::Color32 = egui::Color32::from_rgb(38, 40, 46);
const TEXT: egui::Color32 = egui::Color32::from_rgb(228, 230, 235);
const MUTED: egui::Color32 = egui::Color32::from_rgb(138, 144, 156);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(120, 148, 255);
const USER_BUBBLE: egui::Color32 = egui::Color32::from_rgb(38, 41, 48);
const OK: egui::Color32 = egui::Color32::from_rgb(70, 190, 120);

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Text,
    Image,
    Video,
}

/// 极简线性图标（纯矢量绘制，不依赖字体或图片）
#[derive(Clone, Copy, PartialEq)]
enum IconKind {
    Chat,
    Image,
    Film,
    Battery,
    Bolt,
}

fn draw_icon(ui: &mut egui::Ui, kind: IconKind, color: egui::Color32, size: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let p = ui.painter();
    let st = egui::Stroke::new(1.3, color);
    let full = egui::Rect::from_center_size(rect.center(), egui::vec2(size * 0.82, size * 0.82));
    match kind {
        IconKind::Chat => {
            let body = egui::Rect::from_min_max(
                full.min,
                egui::pos2(full.max.x, full.max.y - size * 0.16),
            );
            p.rect_stroke(body, egui::CornerRadius::same(3), st, egui::StrokeKind::Inside);
            p.line_segment(
                [
                    egui::pos2(body.left() + size * 0.18, body.bottom()),
                    egui::pos2(body.left() + size * 0.20, full.max.y),
                ],
                st,
            );
            p.line_segment(
                [
                    egui::pos2(body.left() + size * 0.20, full.max.y),
                    egui::pos2(body.left() + size * 0.38, body.bottom()),
                ],
                st,
            );
        }
        IconKind::Image => {
            p.rect_stroke(full, egui::CornerRadius::same(3), st, egui::StrokeKind::Inside);
            p.circle_filled(
                egui::pos2(full.left() + size * 0.28, full.top() + size * 0.28),
                size * 0.07,
                color,
            );
            p.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(full.left() + size * 0.10, full.bottom() - size * 0.10),
                    egui::pos2(full.left() + size * 0.42, full.top() + size * 0.46),
                    egui::pos2(full.left() + size * 0.60, full.bottom() - size * 0.10),
                ],
                color,
                egui::Stroke::NONE,
            ));
            p.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(full.left() + size * 0.50, full.bottom() - size * 0.10),
                    egui::pos2(full.left() + size * 0.70, full.top() + size * 0.58),
                    egui::pos2(full.right() - size * 0.08, full.bottom() - size * 0.10),
                ],
                color,
                egui::Stroke::NONE,
            ));
        }
        IconKind::Film => {
            p.rect_stroke(full, egui::CornerRadius::same(3), st, egui::StrokeKind::Inside);
            for i in 0..3 {
                let x = full.left() + size * (0.22 + 0.28 * i as f32);
                p.line_segment(
                    [egui::pos2(x, full.top() + size * 0.10), egui::pos2(x, full.bottom() - size * 0.10)],
                    egui::Stroke::new(1.0, color),
                );
            }
            p.circle_filled(full.center(), size * 0.09, color);
        }
        IconKind::Battery => {
            let body = egui::Rect::from_min_max(
                egui::pos2(full.left(), full.top() + size * 0.10),
                egui::pos2(full.right() - size * 0.10, full.bottom() - size * 0.10),
            );
            p.rect_stroke(body, egui::CornerRadius::same(3), st, egui::StrokeKind::Inside);
            p.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(body.right(), body.center().y - size * 0.07),
                    egui::pos2(body.right() + size * 0.07, body.center().y + size * 0.07),
                ),
                egui::CornerRadius::same(1),
                color,
            );
        }
        IconKind::Bolt => {
            p.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(full.center().x + size * 0.10, full.top()),
                    egui::pos2(full.left() + size * 0.06, full.center().y + size * 0.05),
                    egui::pos2(full.center().x, full.center().y + size * 0.05),
                    egui::pos2(full.center().x - size * 0.10, full.bottom()),
                    egui::pos2(full.right() - size * 0.06, full.center().y - size * 0.05),
                    egui::pos2(full.center().x, full.center().y - size * 0.05),
                ],
                color,
                egui::Stroke::NONE,
            ));
        }
    }
    resp
}

/// 生成窗口/任务栏图标：黑底圆角 + 三道强调色竖条
fn app_icon() -> egui::IconData {
    let n = 64usize;
    let mut rgba = vec![0u8; n * n * 4];
    let accent = (120u8, 148u8, 255u8);
    for y in 0..n {
        for x in 0..n {
            let i = (y * n + x) * 4;
            let (mut r, mut g, mut b, mut a) = (13u8, 14u8, 17u8, 255u8);
            // 圆角裁切
            let c = 12i32;
            let inside = (x as i32) < c && (y as i32) < c
                || (x as i32) < c && (y as i32) > (n as i32 - c)
                || (x as i32) > (n as i32 - c) && (y as i32) < c
                || (x as i32) > (n as i32 - c) && (y as i32) > (n as i32 - c);
            if inside {
                let (cx, cy) = (
                    if (x as i32) < c { c } else { n as i32 - c },
                    if (y as i32) < c { c } else { n as i32 - c },
                );
                let dx = x as i32 - cx;
                let dy = y as i32 - cy;
                if dx * dx + dy * dy > c * c {
                    a = 0;
                }
            }
            // 三道竖条
            let bars = [(18usize, 5usize), (29, 5), (40, 5)];
            for (bx, bw) in bars {
                if x >= bx && x < bx + bw && y >= 16 && y < 48 {
                    r = accent.0;
                    g = accent.1;
                    b = accent.2;
                }
            }
            rgba[i] = r;
            rgba[i + 1] = g;
            rgba[i + 2] = b;
            rgba[i + 3] = a;
        }
    }
    egui::IconData {
        rgba,
        width: n as u32,
        height: n as u32,
    }
}

fn port_open(port: u16) -> bool {
    std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(250),
    )
    .is_ok()
}

/// 把一段 markdown 编成 LayoutJob：**强调** 走粗体族；
/// `fade_last` 是最后一个字符的浮现进度（0=全暗，1=正常亮度），用来做逐字浮现。
fn md_job(
    text: &str,
    size: f32,
    color: egui::Color32,
    fade_last: Option<f32>,
    caret: bool,
) -> egui::text::LayoutJob {
    let dim = egui::Color32::from_rgb(88, 92, 104);
    let n_chars = text.chars().count();
    let mut job = egui::text::LayoutJob::default();
    let mut run = String::new();
    let mut cur: (bool, egui::Color32) = (false, color);

    let flush = |job: &mut egui::text::LayoutJob, run: &mut String, f: (bool, egui::Color32)| {
        if run.is_empty() {
            return;
        }
        let fam = if f.0 {
            egui::FontFamily::Name("bold".into())
        } else {
            egui::FontFamily::Proportional
        };
        job.append(
            run,
            0.0,
            egui::text::TextFormat {
                font_id: egui::FontId::new(size, fam),
                color: f.1,
                line_height: Some(21.0),
                ..Default::default()
            },
        );
        run.clear();
    };

    let mut bold = false;
    let mut it = text.char_indices().peekable();
    let mut abs = 0usize;
    while let Some((_, ch)) = it.next() {
        if ch == '*' {
            if let Some((_, '*')) = it.peek() {
                it.next();
                flush(&mut job, &mut run, cur);
                bold = !bold;
                abs += 2;
                continue;
            }
        }
        let c = match fade_last {
            Some(t) if abs + 1 == n_chars => {
                let t = t.clamp(0.0, 1.0);
                let (a, b) = (dim, color);
                let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
                egui::Color32::from_rgb(
                    mix(a.r(), b.r()),
                    mix(a.g(), b.g()),
                    mix(a.b(), b.b()),
                )
            }
            _ => color,
        };
        let want = (bold, c);
        if want != cur {
            flush(&mut job, &mut run, cur);
            cur = want;
        }
        if ch == '\n' {
            run.push('\n');
        } else {
            run.push(ch);
        }
        abs += 1;
    }
    flush(&mut job, &mut run, cur);
    if caret {
        job.append(
            "▍",
            0.0,
            egui::text::TextFormat {
                font_id: egui::FontId::proportional(size),
                color: egui::Color32::from_rgb(150, 156, 170),
                line_height: Some(21.0),
                ..Default::default()
            },
        );
    }
    job
}

/// 画一个小表格（markdown 管道表格），首行作表头
fn draw_md_table(ui: &mut egui::Ui, rows: &[Vec<String>], id: usize) {
    if rows.is_empty() {
        return;
    }
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).clamp(1, 8);
    egui::Frame::new()
        .fill(egui::Color32::from_rgb(23, 25, 30))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_max_width(560.0);
            egui::Grid::new(("md_table", id))
                .num_columns(cols)
                .striped(true)
                .spacing([18.0, 6.0])
                .show(ui, |ui| {
                    for (r, row) in rows.iter().enumerate() {
                        for c in 0..cols {
                            let cell = row.get(c).map(|s| s.replace("**", "")).unwrap_or_default();
                            let txt = egui::RichText::new(cell).size(12.5);
                            if r == 0 {
                                ui.label(txt.strong().color(egui::Color32::from_rgb(178, 192, 255)));
                            } else {
                                ui.label(txt.color(TEXT));
                            }
                        }
                        ui.end_row();
                    }
                });
        });
}

/// 渲染一条助手消息：普通段落走 md_job，管道表格走 draw_md_table。
/// `visible` = (当前该显示多少个字符, 末字浮现进度)，用来做逐字浮现的动画。
fn draw_assistant(
    ui: &mut egui::Ui,
    text: &str,
    visible: Option<(usize, Option<f32>)>,
    caret: bool,
) {
    // 只渲染到 visible 个字符
    let shown: &str = match visible {
        Some((n, _)) if n < text.chars().count() => match text.char_indices().nth(n) {
            Some((i, _)) => &text[..i],
            None => text,
        },
        _ => text,
    };
    let fade_last = visible.and_then(|(_, f)| f);

    let lines: Vec<&str> = shown.split('\n').collect();
    let mut i = 0usize;
    let mut table_id = 0usize;
    let mut para: Vec<String> = Vec::new();

    fn flush_para(
        ui: &mut egui::Ui,
        para: &mut Vec<String>,
        fade_last: Option<f32>,
        caret: bool,
        last: bool,
    ) {
        if para.is_empty() {
            return;
        }
        let mut joined = String::new();
        for (k, l) in para.iter().enumerate() {
            if k > 0 {
                joined.push('\n');
            }
            let t = l.trim_start();
            if t.starts_with('#') {
                joined.push_str(t.trim_start_matches('#').trim_start());
            } else {
                joined.push_str(l.trim_end());
            }
        }
        para.clear();
        if joined.trim().is_empty() {
            return;
        }
        let job = md_job(&joined, 13.5, TEXT, if last { fade_last } else { None }, last && caret);
        ui.add(egui::Label::new(job).wrap());
    }

    while i < lines.len() {
        let l = lines[i];
        if l.trim_start().starts_with('|') {
            flush_para(ui, &mut para, fade_last, caret, false);
            let mut rows: Vec<Vec<String>> = Vec::new();
            while i < lines.len() && lines[i].trim_start().starts_with('|') {
                let raw = lines[i].trim().trim_matches('|').trim();
                let sep = !raw.is_empty()
                    && raw
                        .chars()
                        .all(|c| c == '-' || c == ':' || c == '|' || c == ' ');
                if !sep && !raw.is_empty() {
                    rows.push(raw.split('|').map(|s| s.trim().to_string()).collect());
                }
                i += 1;
            }
            draw_md_table(ui, &rows, table_id);
            table_id += 1;
            continue;
        }
        para.push(l.to_string());
        i += 1;
    }
    flush_para(ui, &mut para, fade_last, caret, true);
}

/// 文本服务是否真的加载完权重（llama-server 的 /health 为 ok 才算就绪）
fn text_ready() -> bool {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_millis(600)))
        .build()
        .new_agent();
    match agent.get("http://127.0.0.1:8080/health").call() {
        Ok(mut r) => r
            .body_mut()
            .read_to_string()
            .map(|s| s.contains("\"ok\""))
            .unwrap_or(false),
        Err(_) => false,
    }
}

fn spawn(exe: &str, args: &[&str]) -> Option<Child> {
    let mut c = Command::new(exe);
    c.args(args);
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    c.spawn().ok()
}

fn stamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn png_to_image(bytes: &[u8]) -> Option<egui::ColorImage> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

// ---------- 系统状态 ----------
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct MemoryStatusEx {
    len: u32,
    mem_load: u32,
    total: u64,
    avail: u64,
    total_page: u64,
    avail_page: u64,
    total_virt: u64,
    avail_virt: u64,
    avail_ext: u64,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct PowerStatus {
    ac: u8,
    battery_flag: u8,
    percent: u8,
    saver: u8,
    life: u32,
    full: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct FileTime {
    low: u32,
    high: u32,
}

impl FileTime {
    fn v(&self) -> u64 {
        ((self.high as u64) << 32) | self.low as u64
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalMemoryStatusEx(p: *mut MemoryStatusEx) -> i32;
    fn GetSystemPowerStatus(p: *mut PowerStatus) -> i32;
    fn GetCurrentProcess() -> isize;
    fn SetProcessWorkingSetSize(h: isize, min: usize, max: usize) -> i32;
    fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
}

#[derive(Clone)]
struct SysInfo {
    ac_online: bool,
    battery_pct: u8,
    avail_gb: f32,
    total_gb: f32,
    cpu_pct: u8,
}

impl Default for SysInfo {
    fn default() -> Self {
        Self {
            ac_online: true,
            battery_pct: 100,
            avail_gb: 0.0,
            total_gb: 0.0,
            cpu_pct: 0,
        }
    }
}

fn read_mem() -> (f32, f32) {
    let mut m = MemoryStatusEx {
        len: std::mem::size_of::<MemoryStatusEx>() as u32,
        ..Default::default()
    };
    unsafe {
        if GlobalMemoryStatusEx(&mut m) != 0 {
            (m.avail as f32 / 1073741824.0, m.total as f32 / 1073741824.0)
        } else {
            (0.0, 0.0)
        }
    }
}

fn read_power() -> (bool, u8) {
    let mut p = PowerStatus::default();
    unsafe {
        if GetSystemPowerStatus(&mut p) != 0 {
            let pct = if p.percent == 255 { 100 } else { p.percent };
            (p.ac == 1, pct)
        } else {
            (true, 100)
        }
    }
}

fn cpu_times() -> (u64, u64) {
    let mut idle = FileTime::default();
    let mut kern = FileTime::default();
    let mut user = FileTime::default();
    unsafe {
        if GetSystemTimes(&mut idle, &mut kern, &mut user) != 0 {
            (idle.v(), kern.v() + user.v())
        } else {
            (0, 0)
        }
    }
}

fn trim_own_working_set() {
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

#[derive(Clone)]
struct ProcInfo {
    name: String,
    count: usize,
    gb: f32,
}

/// 用 tasklist 查指定名字的进程（名字, 个数, 合计内存 GB）
fn list_procs(names: &[&str]) -> Vec<ProcInfo> {
    let mut out = Vec::new();
    let mut c = Command::new("tasklist");
    c.args(["/FO", "CSV", "/NH"]);
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    let txt = match c.output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).to_string(),
        Err(_) => return out,
    };
    for name in names {
        let mut cnt = 0usize;
        let mut kb_total = 0f64;
        for line in txt.lines() {
            let low = line.to_lowercase();
            if !low.starts_with(&format!("\"{}\"", name.to_lowercase())) {
                continue;
            }
            cnt += 1;
            let cols: Vec<&str> = line.split("\",\"").collect();
            if let Some(mem) = cols.get(4) {
                let digits: String = mem.chars().filter(|c| c.is_ascii_digit()).collect();
                if let Ok(k) = digits.parse::<f64>() {
                    kb_total += k;
                }
            }
        }
        out.push(ProcInfo {
            name: name.trim_end_matches(".exe").to_string(),
            count: cnt,
            gb: (kb_total / 1048576.0) as f32,
        });
    }
    out
}

/// 强杀同名进程，返回杀掉的个数
fn kill_proc(name: &str) -> usize {
    let before = list_procs(&[name])[0].count;
    if before == 0 {
        return 0;
    }
    let mut c = Command::new("taskkill");
    c.args(["/IM", name, "/F"]);
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    let _ = c.output();
    before
}

/// 清理视频临时帧目录，返回删除个数
fn clean_frames_dirs() -> usize {
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(OUT_DIR) {
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if p.is_dir() {
                if let Some(name) = p.file_name().and_then(|x| x.to_str()) {
                    if name.starts_with("frames_") {
                        if std::fs::remove_dir_all(&p).is_ok() {
                            n += 1;
                        }
                    }
                }
            }
        }
    }
    n
}

/// 流式对话事件：逐字增量 / 结束 / 出错
enum ChatEvent {
    Delta(String),
    Done,
    Err(String),
}

struct ChatState {
    msgs: Vec<(bool, String)>,
    input: String,
    busy: bool,
    started: Option<Instant>,
    /// 当前这一轮已经收到的字符数，用于显示「已输出 N 字」
    got: usize,
    rx: Option<Receiver<ChatEvent>>,
    /// 实际上屏的字符数（逐字浮现的进度）
    reveal: usize,
    /// 上一个字符浮现的时刻，用来算当前这个字的亮度
    step_at: Instant,
    /// 每个字符浮现所需的毫秒数（可用 HUB_FADE_MS 覆盖，默认 40）
    step_ms: u64,
    /// 逐字浮现开关（关掉=整段直接出现，CPU 回落到 1.1 水平）
    animate: bool,
}

impl ChatState {
    fn new() -> Self {
        Self {
            msgs: vec![(
                false,
                "本地模型已就绪，全部离线运行。左侧可切换文本模型（8B 或 4B），图片与视频在各自页面。".into(),
            )],
            input: String::new(),
            busy: false,
            started: None,
            got: 0,
            rx: None,
            reveal: 0,
            step_at: Instant::now(),
            step_ms: std::env::var("HUB_FADE_MS")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(40)
                .clamp(4, 2000),
            animate: std::env::var("HUB_NO_ANIM").is_err(),
        }
    }

    /// 还有字符没浮现完（生成结束也得继续把尾巴放出来）
    fn revealing(&self) -> bool {
        self.msgs
            .last()
            .filter(|(u, _)| !*u)
            .map(|(_, m)| m.chars().count() > self.reveal)
            .unwrap_or(false)
    }

    /// 逐字浮现：每 step 毫秒放出一个字符，放出来的字在 step 内由暗变亮；
    /// 返回（已显示字符数，末字亮度 0~1，是否还在浮现）
    fn tick_reveal(&mut self) -> (usize, Option<f32>, bool) {
        const STEP_FAST_MS: u64 = 9;
        let target = self
            .msgs
            .last()
            .filter(|(u, _)| !*u)
            .map(|(_, m)| m.chars().count())
            .unwrap_or(0);
        if self.reveal > target {
            self.reveal = target;
        }
        if !self.animate {
            self.reveal = target;
            return (target, None, false);
        }
        let behind = target - self.reveal;
        // 落后太多（比如一次来了几十字）就加速追，避免动画拖在模型后面
        let step = if behind > 240 { STEP_FAST_MS.min(self.step_ms) } else { self.step_ms };
        if behind > 0 {
            let steps = (self.step_at.elapsed().as_millis() as u64 / step) as usize;
            if steps > 0 {
                self.reveal = (self.reveal + steps).min(target);
                self.step_at += Duration::from_millis(step * steps as u64);
            }
        }
        let more = self.reveal < target;
        let fade = if more {
            Some((self.step_at.elapsed().as_secs_f32() * 1000.0 / step as f32).clamp(0.0, 1.0))
        } else {
            None
        };
        (self.reveal, fade, more)
    }

    /// 下一次重绘的间隔：正好一个字符的浮现步长，才能保证「暗→明」各画一帧
    fn reveal_repaint_ms(&self) -> u64 {
        let target = self
            .msgs
            .last()
            .filter(|(u, _)| !*u)
            .map(|(_, m)| m.chars().count())
            .unwrap_or(0);
        let behind = target.saturating_sub(self.reveal);
        if behind > 240 {
            9
        } else {
            self.step_ms
        }
    }

    fn send(&mut self) {
        let text = self.input.trim().to_string();
        if text.is_empty() || self.busy {
            return;
        }
        self.input.clear();
        self.msgs.push((true, text));
        self.msgs.push((false, String::new())); // 占位，增量会往这里追加
        self.busy = true;
        self.got = 0;
        self.reveal = 0;
        self.step_at = Instant::now();
        self.started = Some(Instant::now());

        let mut history: Vec<serde_json::Value> = Vec::new();
        // 最后一条空的 assistant 占位不参与历史
        for (is_user, m) in self.msgs.iter().take(self.msgs.len() - 1) {
            history.push(json!({
                "role": if *is_user { "user" } else { "assistant" },
                "content": m
            }));
        }
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let body = json!({
                "messages": history,
                "temperature": 0.7,
                "max_tokens": 900,
                "stream": true,
                "chat_template_kwargs": { "enable_thinking": false }
            });
            let res = (|| -> Result<(), String> {
                // 等模型真正加载完（/health=ok），避免刚点发送就撞上 503
                let deadline = Instant::now() + Duration::from_secs(240);
                while Instant::now() < deadline {
                    if text_ready() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(400));
                }
                if !text_ready() {
                    return Err("文本服务启动超时（240 秒），请检查模型文件是否完整".into());
                }

                let agent = ureq::Agent::config_builder()
                    .timeout_global(None)
                    .build()
                    .new_agent();
                let mut last = String::new();
                for _ in 0..4 {
                    let sent = agent
                        .post(&format!("http://127.0.0.1:{}/v1/chat/completions", LLM_PORT))
                        .header("Content-Type", "application/json")
                        .send_json(&body);
                    let resp = match sent {
                        Ok(r) => r,
                        Err(e) => {
                            last = format!("{e}");
                            std::thread::sleep(Duration::from_millis(800));
                            continue;
                        }
                    };
                    // 503（还在加载）会被 ureq 当成 status 错误
                    let mut resp = match resp {
                        r if r.status().is_success() => r,
                        r => {
                            let code = r.status().as_u16();
                            last = format!("HTTP {code}");
                            std::thread::sleep(Duration::from_millis(800));
                            continue;
                        }
                    };

                    let mut reader = resp.body_mut().as_reader();
                    let mut buf = [0u8; 4096];
                    let mut tail = String::new();
                    let mut think_prefix = false;
                    let mut got_any = false;
                    loop {
                        let n = match reader.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => n,
                            Err(e) => return Err(format!("读取流失败: {e}")),
                        };
                        tail.push_str(&String::from_utf8_lossy(&buf[..n]));
                        while let Some(pos) = tail.find('\n') {
                            let line = tail[..pos].trim_end_matches('\r').to_string();
                            tail.drain(..=pos);
                            let Some(data) = line.strip_prefix("data:") else {
                                continue;
                            };
                            let data = data.trim();
                            if data.is_empty() {
                                continue;
                            }
                            if data == "[DONE]" {
                                break;
                            }
                            let Ok(v) = serde_json::from_str::<serde_json::Value>(data) else {
                                continue;
                            };
                            let d = &v["choices"][0]["delta"];
                            if let Some(c) = d["content"].as_str() {
                                if !c.is_empty() {
                                    got_any = true;
                                    let _ = tx.send(ChatEvent::Delta(c.to_string()));
                                }
                            } else if let Some(rc) = d["reasoning_content"].as_str() {
                                if !rc.is_empty() {
                                    got_any = true;
                                    if !think_prefix {
                                        think_prefix = true;
                                        let _ = tx.send(ChatEvent::Delta("（思考）".into()));
                                    }
                                    let _ = tx.send(ChatEvent::Delta(rc.to_string()));
                                }
                            }
                        }
                    }
                    if got_any {
                        return Ok(());
                    }
                    last = "返回为空".into();
                    std::thread::sleep(Duration::from_millis(600));
                }
                Err(format!("模型暂时不可用: {last}"))
            })();
            match res {
                Ok(()) => {
                    let _ = tx.send(ChatEvent::Done);
                }
                Err(e) => {
                    let _ = tx.send(ChatEvent::Err(e));
                }
            }
        });
    }

    fn poll(&mut self) {
        let Some(rx) = self.rx.take() else { return };
        let mut finished = false;
        loop {
            match rx.try_recv() {
                Ok(ChatEvent::Delta(s)) => {
                    self.got += s.chars().count();
                    if let Some(last) = self.msgs.last_mut() {
                        if !last.0 {
                            last.1.push_str(&s);
                        }
                    }
                }
                Ok(ChatEvent::Done) => {
                    finished = true;
                    break;
                }
                Ok(ChatEvent::Err(e)) => {
                    if let Some(last) = self.msgs.last_mut() {
                        if !last.0 && last.1.is_empty() {
                            last.1 = format!("[错误] {e}");
                        } else {
                            last.1.push_str(&format!("\n\n[错误] {e}"));
                        }
                    }
                    finished = true;
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    finished = true;
                    break;
                }
            }
        }
        if finished {
            self.busy = false;
            self.started = None;
        } else {
            self.rx = Some(rx);
        }
    }
}

struct ImageState {
    prompt: String,
    neg: String,
    steps: u32,
    cfg: f32,
    size: usize,
    busy: bool,
    status: String,
    rx: Option<Receiver<Result<(Vec<u8>, String), String>>>,
    shots: Vec<(egui::TextureHandle, String)>,
}

impl ImageState {
    fn new() -> Self {
        Self {
            prompt: "a ginger cat sitting on a wooden windowsill, soft morning light, oil painting"
                .into(),
            neg: "blurry, low quality, watermark, text".into(),
            steps: 4,
            cfg: 1.0,
            size: 0,
            busy: false,
            status: "就绪，4 步 / 512² 约 10 秒".into(),
            rx: None,
            shots: Vec::new(),
        }
    }

    fn dims(&self) -> (u32, u32) {
        match self.size {
            0 => (512, 512),
            1 => (512, 768),
            2 => (768, 512),
            _ => (384, 384),
        }
    }

    fn generate(&mut self) {
        if self.busy {
            return;
        }
        let (w, h) = self.dims();
        let body = json!({
            "prompt": self.prompt,
            "negative_prompt": self.neg,
            "steps": self.steps,
            "cfg_scale": self.cfg,
            "width": w,
            "height": h,
            "seed": -1,
            "batch_size": 1
        });
        self.busy = true;
        self.status = "推理中…".into();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let res = (|| -> Result<(Vec<u8>, String), String> {
                let mut resp = ureq::post(&format!("http://127.0.0.1:{}/sdapi/v1/txt2img", SD_PORT))
                    .header("Content-Type", "application/json")
                    .send_json(&body)
                    .map_err(|e| format!("请求失败: {e}"))?;
                let txt = resp
                    .body_mut()
                    .read_to_string()
                    .map_err(|e| format!("读取失败: {e}"))?;
                let v: serde_json::Value =
                    serde_json::from_str(&txt).map_err(|e| format!("解析失败: {e}"))?;
                let b64 = v["images"][0]
                    .as_str()
                    .ok_or_else(|| "没有返回图片".to_string())?;
                use base64::Engine;
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(b64)
                    .map_err(|e| format!("解码失败: {e}"))?;
                let name = format!("hub_{}.png", stamp());
                let _ = std::fs::write(std::path::Path::new(OUT_DIR).join(&name), &bytes);
                Ok((bytes, name))
            })();
            let _ = tx.send(res);
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let mut got = None;
        if let Some(rx) = &self.rx {
            if let Ok(r) = rx.try_recv() {
                got = Some(r);
            }
        }
        if let Some(r) = got {
            match r {
                Ok((bytes, name)) => match png_to_image(&bytes) {
                    Some(img) => {
                        let tex =
                            ctx.load_texture(format!("img_{}", name), img, egui::TextureOptions::LINEAR);
                        self.shots.insert(0, (tex, name.clone()));
                        self.status = format!("完成，已存 {name}");
                    }
                    None => self.status = "图片解码失败".into(),
                },
                Err(e) => self.status = format!("失败：{e}"),
            }
            self.busy = false;
            self.rx = None;
        }
    }
}

struct VideoState {
    prompt: String,
    steps: u32,
    frames: u32,
    q8: bool,
    busy: bool,
    status: String,
    rx: Option<Receiver<Result<(String, Vec<Vec<u8>>), String>>>,
    texs: Vec<egui::TextureHandle>,
    mp4: Option<String>,
    playing: bool,
    idx: usize,
    last: Instant,
    fps: f32,
}

impl VideoState {
    fn new() -> Self {
        Self {
            prompt: "a ginger cat eating kibble from a bowl, close up, warm morning light".into(),
            steps: 20,
            frames: 12,
            q8: false,
            busy: false,
            status: "就绪，480×320 · 12 帧 · 20 步约 140 秒".into(),
            rx: None,
            texs: Vec::new(),
            mp4: None,
            playing: false,
            idx: 0,
            last: Instant::now(),
            fps: 12.0,
        }
    }

    fn generate(&mut self) {
        if self.busy {
            return;
        }
        let model = if self.q8 { WAN_Q8 } else { WAN_Q4 };
        let out = format!("{}\\hubv_{}.webm", OUT_DIR, stamp());
        let prompt = self.prompt.clone();
        let steps = self.steps.to_string();
        let frames = self.frames.to_string();
        self.busy = true;
        self.status = "采样中，480×320 每步约 4 秒…".into();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let res = (|| -> Result<(String, Vec<Vec<u8>>), String> {
                let mut c = Command::new(SD_CLI);
                c.args([
                    "-M", "vid_gen",
                    "-m", model,
                    "--vae", WAN_VAE,
                    "--t5xxl", WAN_T5,
                    "-p", &prompt,
                    "--steps", &steps,
                    "--cfg-scale", "5",
                    "-W", "480",
                    "-H", "320",
                    "--video-frames", &frames,
                    "--fps", "12",
                    "--temporal-tiling",
                    "-o", &out,
                ]);
                #[cfg(windows)]
                c.creation_flags(CREATE_NO_WINDOW);
                let o = c.output().map_err(|e| format!("启动 sd-cli 失败: {e}"))?;
                if !o.status.success() || !std::path::Path::new(&out).exists() {
                    let log = String::from_utf8_lossy(&o.stderr);
                    let lines: Vec<&str> = log.lines().collect();
                    let tail = lines[lines.len().saturating_sub(3)..].join(" | ");
                    return Err(format!("生成失败: {tail}"));
                }

                let dir = format!("{}\\frames_{}", OUT_DIR, stamp());
                let _ = std::fs::create_dir_all(&dir);
                let mut f = Command::new(FFMPEG);
                f.args(["-y", "-i", &out, &format!("{}\\frames_%04d.png", dir)]);
                #[cfg(windows)]
                f.creation_flags(CREATE_NO_WINDOW);
                let _ = f.output();

                let mut frames_bytes = Vec::new();
                if let Ok(rd) = std::fs::read_dir(&dir) {
                    let mut paths: Vec<_> = rd
                        .filter_map(|e| e.ok())
                        .map(|e| e.path())
                        .filter(|p| p.extension().map(|x| x == "png").unwrap_or(false))
                        .collect();
                    paths.sort();
                    for p in paths {
                        if let Ok(b) = std::fs::read(&p) {
                            frames_bytes.push(b);
                        }
                    }
                }
                Ok((out, frames_bytes))
            })();
            let _ = tx.send(res);
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let mut got = None;
        if let Some(rx) = &self.rx {
            if let Ok(r) = rx.try_recv() {
                got = Some(r);
            }
        }
        if let Some(r) = got {
            match r {
                Ok((path, frames)) => {
                    self.texs.clear();
                    for (i, b) in frames.iter().enumerate() {
                        if let Some(img) = png_to_image(b) {
                            self.texs.push(ctx.load_texture(
                                format!("vf_{}_{}", path, i),
                                img,
                                egui::TextureOptions::LINEAR,
                            ));
                        }
                    }
                    self.mp4 = Some(path.clone());
                    self.idx = 0;
                    self.playing = true;
                    self.last = Instant::now();
                    self.status = format!("完成，{} 帧 · {}", self.texs.len(), path);
                }
                Err(e) => self.status = format!("失败：{e}"),
            }
            self.busy = false;
            self.rx = None;
        }

        if self.playing && !self.texs.is_empty() {
            let dt = self.last.elapsed().as_secs_f32();
            if dt >= 1.0 / self.fps {
                self.last = Instant::now();
                self.idx = (self.idx + 1) % self.texs.len();
                ctx.request_repaint_after(Duration::from_millis((1000.0 / self.fps) as u64));
            } else {
                ctx.request_repaint_after(Duration::from_millis(16));
            }
        }
    }
}

struct App {
    tab: Tab,
    auto_test: bool,
    auto_text: bool,
    sys: SysInfo,
    prev_cpu: (u64, u64),
    last_sys: Instant,
    ignore_risk: bool,
    clean_msg: String,
    residuals: Vec<ProcInfo>,
    frames_dirs: usize,
    /// 缓存的服务在线状态（文本 8080, 画图 8081），每 2 秒刷新，避免每帧做 TCP 探测
    svc: (bool, bool),
    /// 缓存的「模型是否已加载完」，每 400ms 才真正请求一次 /health
    ready_cache: (Instant, bool),
    last_proc: Instant,
    text_child: Option<Child>,
    text_model: usize,
    img_child: Option<Child>,
    chat: ChatState,
    image: ImageState,
    video: VideoState,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\simhei.ttf") {
            fonts.font_data.insert(
                "cjk".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(fam).or_default().insert(0, "cjk".to_owned());
            }
        }
        // 粗体族：微软雅黑 Bold，用来渲染 markdown 的 **强调**
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\msyhbd.ttc") {
            fonts.font_data.insert(
                "cjk-bold".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts.families.insert(
                egui::FontFamily::Name("bold".into()),
                vec!["cjk-bold".to_owned(), "cjk".to_owned()],
            );
        }
        cc.egui_ctx.set_fonts(fonts);

        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals.dark_mode = true;
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = PANEL;
        style.visuals.extreme_bg_color = egui::Color32::from_rgb(24, 25, 29);
        style.visuals.faint_bg_color = PANEL;
        style.visuals.widgets.noninteractive.bg_stroke.color = LINE;
        style.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(30, 32, 37);
        style.visuals.widgets.inactive.fg_stroke.color = TEXT;
        style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(40, 43, 50);
        style.visuals.widgets.active.bg_fill = ACCENT;
        style.visuals.override_text_color = Some(TEXT);
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        cc.egui_ctx.set_style(style);

        Self {
            tab: match std::env::var("HUB_TAB").unwrap_or_default().as_str() {
                "image" => Tab::Image,
                "video" => Tab::Video,
                _ => Tab::Text,
            },
            auto_test: std::env::var("HUB_TEST").is_ok(),
            auto_text: std::env::var("HUB_TEST_TEXT").is_ok(),
            sys: SysInfo::default(),
            prev_cpu: (0, 0),
            last_sys: Instant::now() - Duration::from_secs(5),
            ignore_risk: false,
            clean_msg: String::new(),
            residuals: Vec::new(),
            frames_dirs: 0,
            svc: (false, false),
            ready_cache: (Instant::now() - Duration::from_secs(5), false),
            last_proc: Instant::now() - Duration::from_secs(5),
            text_child: None,
            text_model: std::env::var("HUB_TEXT_MODEL")
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0)
                .min(TEXT_MODELS.len() - 1),
            img_child: None,
            chat: ChatState::new(),
            image: ImageState::new(),
            video: VideoState::new(),
        }
    }

    fn ensure_text(&mut self) {
        if port_open(LLM_PORT) {
            return;
        }
        let m = &TEXT_MODELS[self.text_model];
        let mut args: Vec<&str> = vec![
            "-m",
            m.path,
            "-c",
            "4096",
            "-t",
            "8",
            "--host",
            "127.0.0.1",
            "--port",
            "8080",
        ];
        args.extend_from_slice(m.extra);
        self.text_child = spawn(LLAMA_EXE, &args);
    }

    /// 切换文本模型：先停掉 8080 上的服务（含外部启动的孤儿进程），再按需重启
    fn switch_text_model(&mut self, idx: usize) {
        if idx == self.text_model {
            return;
        }
        self.text_model = idx;
        if let Some(mut c) = self.text_child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        kill_proc("llama-server.exe");
        self.chat.msgs.clear();
        self.chat.msgs.push((
            false,
            format!(
                "已切换到 {}（{}）。下一条消息会自动用新模型启动服务，首次加载稍慢。",
                TEXT_MODELS[idx].name, TEXT_MODELS[idx].size
            ),
        ));
    }

    fn ensure_image(&mut self) {
        if port_open(SD_PORT) {
            return;
        }
        self.img_child = spawn(
            SD_SERVER,
            &[
                "-m", SD_MODEL,
                "--listen-ip", "127.0.0.1",
                "--listen-port", "8081",
                "--output-dir", OUT_DIR,
                "--steps", "4",
                "--cfg-scale", "1.0",
            ],
        );
    }

    fn free_for_video(&mut self) {
        if let Some(mut c) = self.text_child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        if let Some(mut c) = self.img_child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        // 外部启动的同名进程也要清掉，否则共享内存仍被占着
        for name in ["sd-server.exe", "llama-server.exe"] {
            let mut c = Command::new("taskkill");
            c.args(["/IM", name, "/F"]);
            #[cfg(windows)]
            c.creation_flags(CREATE_NO_WINDOW);
            let _ = c.output();
        }
        std::thread::sleep(Duration::from_millis(1500));
    }

    /// 每帧都会问一次「模型加载完没」，但真的发 HTTP 最多 2.5 次/秒，
    /// 否则界面线程会被 600ms 超时的请求拖住，输入就卡了
    fn text_ready_cached(&mut self) -> bool {
        if self.ready_cache.0.elapsed() > Duration::from_millis(400) {
            self.ready_cache = (Instant::now(), text_ready());
        }
        self.ready_cache.1
    }

    fn refresh_sys(&mut self) {
        if self.last_sys.elapsed() < Duration::from_millis(700) {
            return;
        }
        self.last_sys = Instant::now();
        let (avail, total) = read_mem();
        let (ac, pct) = read_power();
        let (idle, busy) = cpu_times();
        let mut cpu = self.sys.cpu_pct;
        if self.prev_cpu.1 > 0 {
            let d_idle = idle.saturating_sub(self.prev_cpu.0) as f64;
            let d_all = busy.saturating_sub(self.prev_cpu.1) as f64;
            if d_all > 0.0 {
                cpu = (((d_all - d_idle) / d_all) * 100.0).clamp(0.0, 100.0) as u8;
            }
        }
        self.prev_cpu = (idle, busy);
        self.sys = SysInfo {
            ac_online: ac,
            battery_pct: pct,
            avail_gb: avail,
            total_gb: total,
            cpu_pct: cpu,
        };

        if self.last_proc.elapsed() > Duration::from_millis(2000) {
            self.last_proc = Instant::now();
            self.svc = (port_open(LLM_PORT), port_open(SD_PORT));
            self.residuals = list_procs(&[
                "sd-server.exe",
                "llama-server.exe",
                "sd-cli.exe",
                "local-painter.exe",
                "local-video.exe",
            ]);
            self.frames_dirs = std::fs::read_dir(OUT_DIR)
                .map(|rd| {
                    rd.filter_map(|e| e.ok())
                        .filter(|e| {
                            e.path().is_dir()
                                && e.file_name()
                                    .to_string_lossy()
                                    .starts_with("frames_")
                        })
                        .count()
                })
                .unwrap_or(0);
        }
    }

    fn clean_memory(&mut self) {
        let before = read_mem().0;
        self.free_for_video();
        trim_own_working_set();
        std::thread::sleep(Duration::from_millis(900));
        let after = read_mem().0;
        self.last_sys = Instant::now() - Duration::from_secs(5);
        self.clean_msg = format!(
            "已清理：释放 {:.1} GB，现有 {:.1} GB 可用",
            (after - before).max(0.0),
            after
        );
    }

    /// (风险等级 0低/1中/2高, 需要内存 GB, 风险说明)
    fn video_risk(&self) -> (u8, f32, Vec<String>) {
        let need = if self.video.q8 { 10.5 } else { 8.6 };
        let mut level: u8 = 0;
        let mut notes: Vec<String> = Vec::new();

        if !self.sys.ac_online {
            level = level.max(1);
            notes.push(format!(
                "正在用电池供电（{}%），GPU 频率与供电受限，曾有 0x119 崩溃记录",
                self.sys.battery_pct
            ));
        }
        if self.sys.avail_gb > 0.0 && self.sys.avail_gb < need {
            level = 2;
            notes.push(format!(
                "可用内存 {:.1} GB < 视频需要 {:.1} GB，极易触发显存调度失败",
                self.sys.avail_gb, need
            ));
        } else if self.sys.avail_gb > 0.0 && self.sys.avail_gb < need + 3.0 {
            level = level.max(1);
            notes.push(format!(
                "可用内存 {:.1} GB 仅略高于需求 {:.1} GB，建议先清理",
                self.sys.avail_gb, need
            ));
        }
        if port_open(LLM_PORT) || port_open(SD_PORT) {
            level = level.max(1);
            notes.push("文本/图片服务仍在占用共享内存，跑视频前会被自动清理".into());
        }
        if self.video.frames > 12 {
            level = level.max(1);
            notes.push(format!(
                "帧数 {} 超过 12 帧的安全线，时序显存会明显上涨",
                self.video.frames
            ));
        }
        if self.video.frames > 20 {
            level = 2;
            notes.push("帧数 > 20 属于高风险区，本机曾多次在此区间崩溃".into());
        }
        if self.video.steps > 24 {
            level = level.max(1);
            notes.push(format!("步数 {} 偏高，采样时间与显存驻留时间都会拉长", self.video.steps));
        }
        if self.video.q8 {
            level = level.max(1);
            notes.push("Q8_0 权重多 1.8 GB，本机建议只在插电且空闲时使用".into());
        }
        if !self.sys.ac_online && self.video.q8 {
            level = 2;
        }
        if notes.is_empty() {
            notes.push("参数与系统状态匹配，可以生成".into());
        }
        (level, need, notes)
    }

    /// 手动清理图片 + 文本模型进程（含外部启动的残留）
    fn clean_others(&mut self) {
        let before = read_mem().0;
        let mut killed = 0usize;
        for n in ["sd-server.exe", "llama-server.exe", "local-painter.exe"] {
            killed += kill_proc(n);
        }
        if let Some(mut c) = self.text_child.take() {
            let _ = c.kill();
        }
        if let Some(mut c) = self.img_child.take() {
            let _ = c.kill();
        }
        trim_own_working_set();
        std::thread::sleep(Duration::from_millis(900));
        let after = read_mem().0;
        self.clean_msg = format!(
            "已清理 {} 个进程，释放 {:.1} GB，现可用 {:.1} GB",
            killed,
            (after - before).max(0.0),
            after
        );
        self.last_sys = Instant::now() - Duration::from_secs(5);
        self.last_proc = Instant::now() - Duration::from_secs(5);
    }

    /// 清掉全部模型进程（含 Wan 的 sd-cli）与临时帧目录
    fn clean_all(&mut self) {
        let before = read_mem().0;
        let mut killed = 0usize;
        for n in [
            "sd-server.exe",
            "llama-server.exe",
            "sd-cli.exe",
            "local-painter.exe",
            "local-video.exe",
        ] {
            killed += kill_proc(n);
        }
        if let Some(mut c) = self.text_child.take() {
            let _ = c.kill();
        }
        if let Some(mut c) = self.img_child.take() {
            let _ = c.kill();
        }
        let dirs = clean_frames_dirs();
        trim_own_working_set();
        std::thread::sleep(Duration::from_millis(1000));
        let after = read_mem().0;
        self.clean_msg = format!(
            "已清理 {} 个进程 + {} 个临时帧目录，释放 {:.1} GB，现可用 {:.1} GB",
            killed,
            dirs,
            (after - before).max(0.0),
            after
        );
        self.last_sys = Instant::now() - Duration::from_secs(5);
        self.last_proc = Instant::now() - Duration::from_secs(5);
    }

    fn side(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav")
            .exact_width(214.0)
            .frame(egui::Frame::new().fill(SIDE).inner_margin(14))
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("本地模型中心")
                        .size(17.0)
                        .strong()
                        .color(TEXT),
                );
                ui.label(
                    egui::RichText::new("1.3 测试版 · 全部离线 · 无审查权重")
                        .size(11.0)
                        .color(MUTED),
                );
                ui.add_space(16.0);

                let text_label = if self.text_model == 1 {
                    "Qwen3 4B"
                } else {
                    "Llama 3.1 8B"
                };
                let items = [
                    (Tab::Text, "文本对话", text_label),
                    (Tab::Image, "图片生成", "SD turbo"),
                    (Tab::Video, "视频生成", "Wan 2.2 5B"),
                ];
                for (t, name, model) in items {
                    let selected = self.tab == t;
                    let fill = if selected {
                        egui::Color32::from_rgb(33, 36, 44)
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    let resp = egui::Frame::new()
                        .fill(fill)
                        .corner_radius(8)
                        .inner_margin(egui::Margin::symmetric(10, 9))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let ic = match t {
                                    Tab::Text => IconKind::Chat,
                                    Tab::Image => IconKind::Image,
                                    Tab::Video => IconKind::Film,
                                };
                                draw_icon(
                                    ui,
                                    ic,
                                    if selected { ACCENT } else { MUTED },
                                    15.0,
                                );
                                ui.add_space(2.0);
                                ui.label(
                                    egui::RichText::new(name)
                                        .size(14.0)
                                        .color(if selected { TEXT } else { MUTED }),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new(model).size(10.5).color(
                                                if selected {
                                                    ACCENT
                                                } else {
                                                    egui::Color32::from_rgb(90, 95, 105)
                                                },
                                            ),
                                        );
                                    },
                                );
                            });
                        })
                        .response;
                    if resp.interact(egui::Sense::click()).clicked() {
                        self.tab = t;
                    }
                    ui.add_space(2.0);
                }

                ui.add_space(18.0);
                ui.separator();
                ui.add_space(10.0);

                let (t_ok, i_ok) = self.svc;
                ui.horizontal(|ui| {
                    draw_icon(ui, IconKind::Chat, if t_ok { OK } else { MUTED }, 12.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "文本服务 :8080 · {}",
                            if t_ok { "在线" } else { "离线" }
                        ))
                        .size(11.5)
                        .color(MUTED),
                    );
                });
                ui.horizontal(|ui| {
                    draw_icon(ui, IconKind::Image, if i_ok { OK } else { MUTED }, 12.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "画图服务 :8081 · {}",
                            if i_ok { "在线" } else { "离线" }
                        ))
                        .size(11.5)
                        .color(MUTED),
                    );
                });

                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("文本模型")
                        .size(10.0)
                        .color(egui::Color32::from_rgb(85, 90, 100)),
                );
                let cur = format!(
                    "{} · {}",
                    TEXT_MODELS[self.text_model].name, TEXT_MODELS[self.text_model].size
                );
                let mut idx = self.text_model;
                egui::ComboBox::from_id_salt("text_model_sel")
                    .width(ui.available_width())
                    .selected_text(egui::RichText::new(cur).size(11.0))
                    .show_ui(ui, |ui| {
                        for (i, m) in TEXT_MODELS.iter().enumerate() {
                            ui.selectable_value(
                                &mut idx,
                                i,
                                egui::RichText::new(format!("{} · {}", m.name, m.size)).size(11.0),
                            );
                        }
                    });
                if idx != self.text_model {
                    self.switch_text_model(idx);
                }

                ui.add_space(6.0);
                let mut anim = self.chat.animate;
                if ui
                    .checkbox(&mut anim, egui::RichText::new("逐字浮现").size(11.0).color(MUTED))
                    .on_hover_text("每个字符由暗渐亮地出现；关掉则直接整段追加，CPU 占用回落到 1.1 水平")
                    .changed()
                {
                    self.chat.animate = anim;
                }

                ui.add_space(10.0);
                if ui
                    .add_sized([ui.available_width(), 30.0], egui::Button::new("启动全部服务"))
                    .clicked()
                {
                    self.ensure_text();
                    self.ensure_image();
                }
                if ui
                    .add_sized([ui.available_width(), 28.0], egui::Button::new("停止服务"))
                    .clicked()
                {
                    if let Some(mut c) = self.text_child.take() {
                        let _ = c.kill();
                    }
                    if let Some(mut c) = self.img_child.take() {
                        let _ = c.kill();
                    }
                }
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("服务后台常驻，关窗口不自动退出子进程")
                        .size(10.0)
                        .color(egui::Color32::from_rgb(85, 90, 100)),
                );
            });
    }

    fn chat_ui(&mut self, ui: &mut egui::Ui) {
        egui::TopBottomPanel::bottom("chat_input")
            .frame(
                egui::Frame::new()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(18, 10)),
            )
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    let w = ui.available_width() - 92.0;
                    let resp = ui.add_sized(
                        [w, 38.0],
                        egui::TextEdit::singleline(&mut self.chat.input)
                            .hint_text("说点什么…")
                            .margin(egui::Margin::symmetric(10, 10)),
                    );
                    let enter =
                        resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let btn = ui.add_sized(
                        [84.0, 38.0],
                        egui::Button::new(if self.chat.busy { "生成中" } else { "发送" }).fill(
                            if self.chat.busy { LINE } else { ACCENT },
                        ),
                    );
                    if (enter || btn.clicked()) && !self.chat.busy {
                        self.chat.send();
                        resp.request_focus();
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(18, 14)),
            )
            .show_inside(ui, |ui| {
                // 先把逐字浮现的进度算出来（会改 self.chat，必须在借用 msgs 之前做）
                let (visible, fade, revealing) = self.chat.tick_reveal();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        let n_msgs = self.chat.msgs.len();
                        let blink = (ui.input(|i| i.time) * 2.0) as u64 % 2 == 0;
                        for (idx, (is_user, msg)) in self.chat.msgs.iter().enumerate() {
                            ui.add_space(6.0);
                            let typing = self.chat.busy && idx + 1 == n_msgs && !*is_user;
                            ui.horizontal(|ui| {
                                if *is_user {
                                    ui.add_space((ui.available_width() * 0.22).max(0.0));
                                }
                                let bg = if *is_user {
                                    USER_BUBBLE
                                } else {
                                    egui::Color32::TRANSPARENT
                                };
                                egui::Frame::new()
                                    .fill(bg)
                                    .corner_radius(10)
                                    .inner_margin(egui::Margin::symmetric(13, 10))
                                    .show(ui, |ui| {
                                        ui.set_max_width(560.0);
                                        if *is_user {
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(msg)
                                                        .size(13.5)
                                                        .color(TEXT)
                                                        .line_height(Some(21.0)),
                                                )
                                                .wrap(),
                                            );
                                        } else {
                                            ui.vertical(|ui| {
                                                ui.set_max_width(560.0);
                                                // 最后一条助手消息按浮现进度显示（生成结束后尾巴也继续放）
                                                let vis = if idx + 1 == n_msgs {
                                                    Some((visible, fade))
                                                } else {
                                                    None
                                                };
                                                draw_assistant(ui, msg, vis, typing && blink);
                                            });
                                        }
                                    });
                            });
                        }
                        if self.chat.busy {
                            let streamed = self.chat.msgs.last().map(|(u, m)| !*u && !m.is_empty()).unwrap_or(false);
                            if streamed {
                                // 已经在逐字往外吐了，只留一行轻提示
                                ui.add_space(4.0);
                                ui.label(
                                    egui::RichText::new(format!("已输出 {} 字", self.chat.got))
                                        .size(10.5)
                                        .color(egui::Color32::from_rgb(95, 100, 112)),
                                );
                                ui.ctx().request_repaint_after(Duration::from_millis(
                                    if revealing { self.chat.reveal_repaint_ms() } else { 120 },
                                ));
                            } else {
                            ui.add_space(8.0);
                            let elapsed = self
                                .chat
                                .started
                                .map(|t| t.elapsed().as_secs_f32())
                                .unwrap_or(0.0);
                            let loading = !self.text_ready_cached();
                            let dots = match ((elapsed * 2.0) as u32) % 4 {
                                0 => "",
                                1 => ".",
                                2 => "..",
                                _ => "...",
                            };
                            let (phase, hint) = if loading {
                                (
                                    format!("正在启动文本服务，加载权重中{dots}"),
                                    "首次加载 8B 约 10–15 秒，4B 约 5–8 秒；服务常驻后就不必再等",
                                )
                            } else {
                                (
                                    format!("正在生成{dots}"),
                                    "已连上服务，正在推理；输出越长耗时越久，可继续等待",
                                )
                            };
                            ui.label(egui::RichText::new(&phase).size(12.5).color(ACCENT));
                            ui.label(
                                egui::RichText::new(format!("已用 {:.1} 秒 · {}", elapsed, hint))
                                    .size(10.5)
                                    .color(MUTED),
                            );
                            // 不确定进度条：一段高亮在小轨道里来回扫
                            let (bar, _) = ui.allocate_exact_size(
                                egui::vec2(220.0, 4.0),
                                egui::Sense::hover(),
                            );
                            let p = ui.painter();
                            p.rect_filled(bar, egui::CornerRadius::same(2), LINE);
                            let t = (elapsed * 0.8).fract();
                            let seg_w = bar.width() * 0.32;
                            let x = bar.left() + (bar.width() - seg_w) * (1.0 - (2.0 * t - 1.0).abs());
                            p.rect_filled(
                                egui::Rect::from_min_size(
                                    egui::pos2(x, bar.top()),
                                    egui::vec2(seg_w, bar.height()),
                                ),
                                egui::CornerRadius::same(2),
                                ACCENT,
                            );
                            ui.ctx().request_repaint_after(Duration::from_millis(120));
                            }
                        }
                    });
            });
    }

    fn image_ui(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::right("image_params")
            .exact_width(330.0)
            .frame(egui::Frame::new().fill(PANEL).inner_margin(14))
            .show_inside(ui, |ui| {
                ui.label(egui::RichText::new("图片生成").size(15.0).strong());
                ui.label(
                    egui::RichText::new("sd_turbo · SD2.x · 4 步出图")
                        .size(11.0)
                        .color(MUTED),
                );
                ui.add_space(10.0);

                ui.label(egui::RichText::new("提示词").size(11.5).color(MUTED));
                ui.add(
                    egui::TextEdit::multiline(&mut self.image.prompt)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );
                ui.label(
                    egui::RichText::new("反向提示词（CFG>4 才生效）")
                        .size(11.5)
                        .color(MUTED),
                );
                ui.add(
                    egui::TextEdit::multiline(&mut self.image.neg)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                );

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("步数").size(11.5).color(MUTED));
                    ui.add(egui::DragValue::new(&mut self.image.steps).range(1..=40));
                    ui.label(egui::RichText::new("CFG").size(11.5).color(MUTED));
                    ui.add(
                        egui::DragValue::new(&mut self.image.cfg)
                            .range(0.5..=12.0)
                            .speed(0.1),
                    );
                });

                ui.add_space(4.0);
                ui.label(egui::RichText::new("尺寸").size(11.5).color(MUTED));
                egui::ComboBox::from_id_salt("size")
                    .selected_text(match self.image.size {
                        0 => "512 × 512",
                        1 => "512 × 768",
                        2 => "768 × 512",
                        _ => "384 × 384",
                    })
                    .width(160.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.image.size, 0, "512 × 512");
                        ui.selectable_value(&mut self.image.size, 1, "512 × 768");
                        ui.selectable_value(&mut self.image.size, 2, "768 × 512");
                        ui.selectable_value(&mut self.image.size, 3, "384 × 384");
                    });

                ui.add_space(12.0);
                let btn = ui.add_enabled(
                    !self.image.busy,
                    egui::Button::new(if self.image.busy { "生成中…" } else { "生成" })
                        .fill(ACCENT)
                        .min_size(egui::vec2(ui.available_width(), 36.0)),
                );
                if btn.clicked() {
                    self.ensure_image();
                    self.image.generate();
                }
                ui.add_space(6.0);
                ui.label(egui::RichText::new(&self.image.status).size(11.0).color(MUTED));
                ui.add_space(10.0);
                if ui
                    .add_sized([ui.available_width(), 28.0], egui::Button::new("打开输出目录"))
                    .clicked()
                {
                    let _ = Command::new("explorer").arg(OUT_DIR).spawn();
                }
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(14))
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.image.shots.is_empty() {
                        ui.centered_and_justified(|ui| {
                            ui.label(
                                egui::RichText::new("生成的图会出现在这里")
                                    .color(egui::Color32::from_rgb(80, 85, 95)),
                            );
                        });
                        return;
                    }
                    for (tex, name) in &self.image.shots {
                        let avail = ui.available_width().min(560.0);
                        let size = tex.size_vec2();
                        let scale = (avail / size.x).min(1.0);
                        ui.add(
                            egui::Image::new(tex)
                                .fit_to_exact_size(size * scale)
                                .corner_radius(8),
                        );
                        ui.label(egui::RichText::new(name).size(10.5).color(MUTED));
                        ui.add_space(10.0);
                    }
                });
            });
    }

    fn video_ui(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::right("video_params")
            .exact_width(330.0)
            .frame(egui::Frame::new().fill(PANEL).inner_margin(14))
            .show_inside(ui, |ui| {
                ui.label(egui::RichText::new("视频生成").size(15.0).strong());
                ui.label(
                    egui::RichText::new("Wan 2.2 TI2V 5B · 480×320 安全上限")
                        .size(11.0)
                        .color(MUTED),
                );
                ui.add_space(10.0);

                ui.label(egui::RichText::new("提示词").size(11.5).color(MUTED));
                ui.add(
                    egui::TextEdit::multiline(&mut self.video.prompt)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("步数").size(11.5).color(MUTED));
                    ui.add(egui::DragValue::new(&mut self.video.steps).range(4..=40));
                    ui.label(egui::RichText::new("帧数").size(11.5).color(MUTED));
                    ui.add(egui::DragValue::new(&mut self.video.frames).range(5..=32));
                });

                ui.add_space(4.0);
                ui.label(egui::RichText::new("量化").size(11.5).color(MUTED));
                egui::ComboBox::from_id_salt("wan_q")
                    .selected_text(if self.video.q8 {
                        "Q8_0（画质好）"
                    } else {
                        "Q4_K_M（快）"
                    })
                    .width(180.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.video.q8, false, "Q4_K_M（快）");
                        ui.selectable_value(&mut self.video.q8, true, "Q8_0（画质好）");
                    });

                ui.add_space(12.0);

                // ---- 系统状态与风险 ----
                let (risk, need, notes) = self.video_risk();
                let (risk_txt, risk_color) = match risk {
                    0 => ("低 · 可以生成", OK),
                    1 => ("中 · 建议先清理内存", egui::Color32::from_rgb(230, 180, 70)),
                    _ => ("高 · 很可能崩溃", egui::Color32::from_rgb(235, 90, 90)),
                };
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(26, 27, 32))
                    .corner_radius(8)
                    .inner_margin(egui::Margin::symmetric(10, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let power = if self.sys.ac_online {
                                format!("⚡ 插电")
                            } else {
                                format!("🔋 电池 {}%", self.sys.battery_pct)
                            };
                            ui.label(
                                egui::RichText::new(power).size(11.5).color(if self.sys.ac_online {
                                    OK
                                } else {
                                    egui::Color32::from_rgb(230, 180, 70)
                                }),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "内存 {:.1}/{:.0} GB",
                                    self.sys.avail_gb, self.sys.total_gb
                                ))
                                .size(11.5)
                                .color(MUTED),
                            );
                            ui.label(
                                egui::RichText::new(format!("CPU {}%", self.sys.cpu_pct))
                                    .size(11.5)
                                    .color(MUTED),
                            );
                        });
                        ui.add_space(3.0);
                        ui.label(
                            egui::RichText::new(format!("风险：{risk_txt}（需 ≈{need:.1} GB）"))
                                .size(11.5)
                                .color(risk_color),
                        );
                        for n in notes.iter().take(4) {
                            ui.label(
                                egui::RichText::new(format!("· {n}"))
                                    .size(10.5)
                                    .color(egui::Color32::from_rgb(150, 156, 168)),
                            );
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.button("清理内存").clicked() {
                                self.clean_memory();
                            }
                            ui.checkbox(&mut self.ignore_risk, "忽略风险强制生成");
                        });
                        if !self.clean_msg.is_empty() {
                            ui.label(
                                egui::RichText::new(&self.clean_msg)
                                    .size(10.5)
                                    .color(OK),
                            );
                        }
                    });

                // ---- 残留进程明细 ----
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(24, 25, 29))
                    .corner_radius(8)
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            egui::RichText::new("残留占用（每 2 秒刷新）")
                                .size(11.0)
                                .color(MUTED),
                        );
                        for p in &self.residuals {
                            let running = p.count > 0;
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(if running { "●" } else { "○" })
                                        .size(10.0)
                                        .color(if running { egui::Color32::from_rgb(230, 180, 70) } else { egui::Color32::from_rgb(70, 75, 85) }),
                                );
                                ui.label(
                                    egui::RichText::new(&p.name)
                                        .size(10.5)
                                        .color(if running { TEXT } else { egui::Color32::from_rgb(95, 100, 110) }),
                                );
                                ui.label(
                                    egui::RichText::new(if running {
                                        format!("{} 个 · {:.1} GB", p.count, p.gb)
                                    } else {
                                        "未运行".to_string()
                                    })
                                    .size(10.5)
                                    .color(MUTED),
                                );
                            });
                        }
                        if self.frames_dirs > 0 {
                            ui.label(
                                egui::RichText::new(format!(
                                    "临时帧目录 {} 个（可随清理一并删除）",
                                    self.frames_dirs
                                ))
                                .size(10.5)
                                .color(MUTED),
                            );
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.button("清理图片+文本").clicked() {
                                self.clean_others();
                            }
                            if ui.button("清理全部残留").clicked() {
                                self.clean_all();
                            }
                        });
                    });

                ui.add_space(8.0);
                let allowed = !self.video.busy && (risk < 2 || self.ignore_risk);
                let btn = ui.add_enabled(
                    allowed,
                    egui::Button::new(if self.video.busy { "生成中…" } else { "生成视频" })
                        .fill(if allowed { ACCENT } else { LINE })
                        .min_size(egui::vec2(ui.available_width(), 36.0)),
                );
                if btn.clicked() {
                    self.clean_memory();
                    self.video.generate();
                }
                if !allowed && !self.video.busy {
                    ui.label(
                        egui::RichText::new("当前状态被判定为高风险，已锁定生成按钮")
                            .size(10.5)
                            .color(egui::Color32::from_rgb(235, 90, 90)),
                    );
                }
                ui.add_space(6.0);
                ui.label(egui::RichText::new(&self.video.status).size(11.0).color(MUTED));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("重播").clicked() {
                        self.video.idx = 0;
                        self.video.playing = true;
                        self.video.last = Instant::now();
                    }
                    if ui.button("用播放器打开").clicked() {
                        if let Some(p) = &self.video.mp4 {
                            let _ = Command::new("cmd").args(["/C", "start", "", p]).spawn();
                        }
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(14))
            .show_inside(ui, |ui| {
                if self.video.texs.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            egui::RichText::new("生成的视频会在这里逐帧播放")
                                .color(egui::Color32::from_rgb(80, 85, 95)),
                        );
                    });
                    return;
                }
                let idx = self.video.idx.min(self.video.texs.len() - 1);
                let tex = &self.video.texs[idx];
                let size = tex.size_vec2();
                let avail = ui.available_width().min(720.0);
                let scale = (avail / size.x).min(1.0);
                ui.add(
                    egui::Image::new(tex)
                        .fit_to_exact_size(size * scale)
                        .corner_radius(8),
                );
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(format!(
                        "第 {}/{} 帧 · {} fps",
                        idx + 1,
                        self.video.texs.len(),
                        self.video.fps
                    ))
                    .size(11.0)
                    .color(MUTED),
                );
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 先把整窗背景铺一遍：任何面板之间没画到的缝隙都不会露出黑色。
        // 必须用 egui 自己的 background 层，否则会盖在面板之上（新建同序层会排在后面）。
        let screen = ctx.screen_rect();
        ctx.layer_painter(egui::LayerId::background())
            .rect_filled(screen, 0.0, SIDE);

        self.chat.poll();
        self.image.poll(ctx);
        self.video.poll(ctx);
        self.refresh_sys();

        if self.auto_text {
            self.auto_text = false;
            self.chat.input = std::env::var("HUB_TEST_PROMPT")
                .unwrap_or_else(|_| "用三句话介绍一下秦皇岛".into());
            self.ensure_text();
            self.chat.send();
        }

        if self.chat.busy || self.image.busy || self.video.busy || self.chat.revealing() {
            let ms = if self.chat.revealing() {
                self.chat.reveal_repaint_ms()
            } else {
                250
            };
            ctx.request_repaint_after(Duration::from_millis(ms));
        }

        if self.auto_test && self.tab == Tab::Image && !self.image.busy && port_open(SD_PORT) {
            self.auto_test = false;
            self.image.generate();
        }

        if self.auto_test && self.tab == Tab::Video && !self.video.busy {
            self.auto_test = false;
            self.video.steps = 8;
            self.video.frames = 6;
            self.free_for_video();
            self.video.generate();
        }

        self.side(ctx);

        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(SIDE)
                    .inner_margin(egui::Margin::symmetric(14, 5)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (t_ok, i_ok) = self.svc;
                    draw_icon(ui, IconKind::Chat, if t_ok { OK } else { MUTED }, 11.0);
                    ui.label(
                        egui::RichText::new(if t_ok { "文本 在线" } else { "文本 离线" })
                            .size(10.5)
                            .color(MUTED),
                    );
                    ui.add_space(6.0);
                    draw_icon(ui, IconKind::Image, if i_ok { OK } else { MUTED }, 11.0);
                    ui.label(
                        egui::RichText::new(if i_ok { "画图 在线" } else { "画图 离线" })
                            .size(10.5)
                            .color(MUTED),
                    );
                    ui.add_space(10.0);
                    if self.sys.ac_online {
                        draw_icon(ui, IconKind::Bolt, OK, 11.0);
                    } else {
                        draw_icon(ui, IconKind::Battery, egui::Color32::from_rgb(230, 180, 70), 11.0);
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · 内存 {:.1}/{:.0} GB",
                            if self.sys.ac_online {
                                "插电".to_string()
                            } else {
                                format!("电池 {:.0}%", self.sys.battery_pct)
                            },
                            self.sys.avail_gb,
                            self.sys.total_gb
                        ))
                        .size(10.5)
                        .color(MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new("egui · 无 WebView2 依赖")
                                .size(10.0)
                                .color(egui::Color32::from_rgb(85, 90, 100)),
                        );
                    });
                });
            });

        let tab = self.tab;
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG))
            .show(ctx, |ui| match tab {
                Tab::Text => self.chat_ui(ui),
                Tab::Image => self.image_ui(ui),
                Tab::Video => self.video_ui(ui),
            });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([880.0, 560.0])
            .with_icon(std::sync::Arc::new(app_icon()))
            .with_title("本地模型中心"),
        ..Default::default()
    };
    eframe::run_native(
        "本地模型中心",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}




#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_hits_only_last_char() {
        let dim = egui::Color32::from_rgb(88, 92, 104);
        let job = md_job("长江三峡位于", 13.5, TEXT, Some(0.0), false);
        let last = job.sections.last().unwrap();
        assert_eq!(last.format.color, dim, "末字应为暗色");
        let first = job.sections.first().unwrap();
        assert_eq!(first.format.color, TEXT, "前面的字应为正常色");
        assert_eq!(last.byte_range.end, "长江三峡位于".len());
    }

    #[test]
    fn fade_full_brightness_matches_text() {
        let job = md_job("abc", 13.5, TEXT, Some(1.0), false);
        for s in &job.sections {
            assert_eq!(s.format.color, TEXT);
        }
    }
}
//! wnet: a network traffic monitor for Wayland, meant to sit minimized with
//! its window icon showing a speedometer, rx/tx lights and a traffic graph.
//!
//! Port of wmnet by Jesse B. Off and Katharine Osborne (GPL), redrawn from
//! its drawing code with the X11 `5x8` font and its arrow bitmap.

mod net;

use std::time::{Duration, Instant};

use iconlets::{Iconlet, Image, Status, parse_color};
use net::Counters;

const BLACK: u32 = 0xFF00_0000;
const WHITE: u32 = 0xFFFF_FFFF;
/// X color (12000, 12000, 12000).
const DARK_GREY: u32 = 0xFF2E_2E2E;
/// X color (32000, 32000, 32000).
const GREY: u32 = 0xFF7D_7D7D;

/// wmnet's 64x64 window is shaped to this 56x56 area.
const VISIBLE: (isize, isize, usize) = (4, 4, 56);
/// Width of the graph, inside its box's left and right borders.
const GRAPH_WIDTH: usize = 54;

/// Up (tx) and down (rx) arrows, 7x9 each, as an XBM: 2 bytes per row,
/// least significant bit leftmost.
const ARROWS: [u8; 18] = [
    0x08, 0x04, 0x1c, 0x04, 0x3e, 0x04, 0x7f, 0x04, 0x08, 0x04, 0x88, 0x3f, 0x08, 0x1f, 0x08, 0x0e,
    0x08, 0x04,
];

struct Options {
    device: Option<String>,
    logscale: bool,
    /// Bytes per second at the top of the graph.
    max_rate: f64,
    tx: Shades,
    rx: Shades,
    label: Option<String>,
    label_fg: u32,
    label_bg: u32,
}

/// Low, normal and high intensity of a color, like wmnet's shadesOf().
#[derive(Clone, Copy)]
struct Shades([u32; 3]);

impl Shades {
    fn of(color: u32) -> Shades {
        let dim = |c: u32| {
            let ch = |shift: u32| ((c >> shift & 0xFF) * 8 / 10) << shift;
            0xFF00_0000 | ch(16) | ch(8) | ch(0)
        };
        Shades([dim(dim(color)), dim(color), color])
    }

    fn high(self) -> u32 {
        self.0[2]
    }
}

/// One measurement of the monitored interface.
#[derive(Clone, Default, Debug)]
struct Sample {
    iface: Option<String>,
    /// Bytes per second.
    rx_rate: f64,
    tx_rate: f64,
    /// Bytes since the previous sample.
    rx_bytes: u64,
    tx_bytes: u64,
    /// Whether packets went through since the previous sample.
    rx: bool,
    tx: bool,
}

/// Turns counter readings into samples.
struct Monitor {
    device: Option<String>,
    last: Option<(String, Counters, Instant)>,
}

impl Monitor {
    fn sample(&mut self) -> Sample {
        let iface = self.device.clone().or_else(net::default_interface);
        let counters = iface.as_deref().and_then(net::counters);
        let now = Instant::now();
        let (Some(iface), Some(counters)) = (iface.clone(), counters) else {
            self.last = None;
            return Sample {
                iface,
                ..Sample::default()
            };
        };
        let mut sample = Sample {
            iface: Some(iface.clone()),
            ..Sample::default()
        };
        // Measure against the previous reading of the same interface; a new
        // interface (or reset counters) starts from scratch.
        if let Some((last_iface, last, then)) = &self.last
            && *last_iface == iface
            && counters.rx_bytes >= last.rx_bytes
            && counters.tx_bytes >= last.tx_bytes
        {
            let secs = now.duration_since(*then).as_secs_f64().max(1e-3);
            sample.rx_bytes = counters.rx_bytes - last.rx_bytes;
            sample.tx_bytes = counters.tx_bytes - last.tx_bytes;
            sample.rx_rate = sample.rx_bytes as f64 / secs;
            sample.tx_rate = sample.tx_bytes as f64 / secs;
            sample.rx = counters.rx_packets != last.rx_packets;
            sample.tx = counters.tx_packets != last.tx_packets;
        }
        self.last = Some((iface, counters, now));
        sample
    }
}

/// The scrolling graph: rx grows from the bottom, tx from the top, whichever
/// is faster drawn in front, each shaded towards its tip.
struct Graph {
    img: Image,
}

impl Graph {
    fn new(height: usize) -> Graph {
        let mut img = Image::new(GRAPH_WIDTH, height);
        img.fill_rect(0, 0, GRAPH_WIDTH, height, DARK_GREY);
        Graph { img }
    }

    /// Scrolls left and draws `s` in the new rightmost column, like wmnet's
    /// tock().
    fn push(&mut self, s: &Sample, opts: &Options) {
        let (w, h) = (self.img.width, self.img.height);
        self.img = self.img.crop(1, 0, w, h);
        let x = (w - 1) as isize;
        let (top, bottom) = (0isize, h as isize - 1);

        let percent = |rate: f64| {
            if opts.logscale {
                (rate / opts.max_rate * 10000.0).max(1.0).log10() / 4.0
            } else {
                rate / opts.max_rate
            }
        };
        let y = ((bottom as f64 - h as f64 * percent(s.rx_rate)) as isize).max(top);
        let yy = ((top as f64 + h as f64 * percent(s.tx_rate)) as isize).min(bottom);

        let mut line = |y1: isize, y2: isize, color: u32| {
            self.img
                .fill_rect(x, y1.min(y2), 1, y1.abs_diff(y2) + 1, color)
        };
        line(y, yy, DARK_GREY);
        // drawColoredLine(): low intensity for the first half from the base,
        // normal up to 90%, high for the tip.
        let mut shaded = |base: isize, tip: isize, shades: Shades| {
            let mut from = base;
            for (brk, color) in [50, 90, 100].into_iter().zip(shades.0) {
                let to = base + (tip - base) * brk / 100;
                line(from, to, color);
                from = to;
            }
        };
        let (rx, tx) = (s.rx_rate, s.tx_rate);
        if (yy == top && s.tx_bytes > 0 && rx > tx) || (rx >= tx && yy != top) {
            shaded(top, yy, opts.tx);
        }
        if y != bottom || s.rx_bytes > 0 {
            shaded(bottom, y, opts.rx);
        }
        if (yy == top && s.tx_bytes > 0) || (rx < tx && yy != top) {
            shaded(top, yy, opts.tx);
        }
    }
}

/// The speedometer text, as wmnet's updateSpeedometer() formats it; `None`
/// below 100 bytes per second.
fn speedometer(rate: f64) -> Option<String> {
    let k = rate / 1000.0;
    Some(match k {
        k if k < 0.1 => return None,
        k if k < 1.0 => format!("{}b/s", (k * 1000.0) as u32),
        k if k < 10.0 => format!("{k:.2}k/s"),
        k if k < 100.0 => format!("{k:.1}k/s"),
        k if k < 1000.0 => format!("{}k/s", k as u32),
        k if k < 10000.0 => format!("{:.2}M/s", k / 1000.0),
        k if k < 100000.0 => format!("{:.1}M/s", k / 1000.0),
        k if k < 1000000.0 => format!("{}M/s", (k / 1000.0) as u32),
        _ => "XXXX".into(),
    })
}

/// The window title: the interface and both rates.
fn title(s: &Sample) -> String {
    fn rate(r: f64) -> String {
        let (value, unit) = [(1e9, "GB/s"), (1e6, "MB/s"), (1e3, "kB/s")]
            .into_iter()
            .find(|&(scale, _)| r >= scale)
            .map_or((r, "B/s"), |(scale, unit)| (r / scale, unit));
        if unit == "B/s" || value >= 100.0 {
            format!("{value:.0} {unit}")
        } else {
            format!("{value:.1} {unit}")
        }
    }
    match &s.iface {
        Some(iface) => format!("{iface}: ↓{} ↑{}", rate(s.rx_rate), rate(s.tx_rate)),
        None => "No network".into(),
    }
}

/// Draws the face like wmnet's redraw(), in its 64x64 coordinates, and
/// returns the visible 56x56 part.
fn face(graph: &Graph, s: &Sample, opts: &Options) -> Image {
    let gh = graph.img.height as isize + 1;
    let bottom = 15 + gh - 1;
    let mut img = Image::new(64, 64);

    img.fill_rect(4, 15, 56, gh as usize, DARK_GREY);
    img.fill_rect(4, 4, 56, 11, BLACK);
    img.fill_rect(4, 15, 1, gh as usize, BLACK);
    img.fill_rect(59, 15, 1, 1, BLACK);
    if let Some(label) = &opts.label {
        img.fill_rect(4, bottom + 1, 56, 11, opts.label_bg);
        img.draw_text(5, 58, label, opts.label_fg);
    }
    img.fill_rect(59, 16, 1, (gh - 1) as usize, WHITE);
    img.fill_rect(4, bottom, 56, 1, WHITE);

    let mut arrow = |col: usize, x: isize, color: u32| {
        for row in 0..9 {
            for c in 0..7 {
                let bit = col + c;
                let set = ARROWS[row * 2 + bit / 8] >> (bit % 8) & 1 != 0;
                img.fill_rect(
                    x + c as isize,
                    5 + row as isize,
                    1,
                    1,
                    if set { color } else { BLACK },
                );
            }
        }
    };
    arrow(0, 46, if s.tx { opts.tx.high() } else { GREY });
    arrow(7, 53, if s.rx { opts.rx.high() } else { GREY });

    img.blit(&graph.img, 5, 15);

    // Whichever is faster, in its color, clipped to (4, 5) 37x8.
    let (rate, color) = if s.tx_rate > s.rx_rate {
        (s.tx_rate, opts.tx.high())
    } else {
        (s.rx_rate, opts.rx.high())
    };
    if let Some(text) = speedometer(rate) {
        let mut speed = Image::new(37, 8);
        speed.draw_text(0, 8, &text, color);
        img.blit(&speed, 4, 5);
    }

    let (x, y, side) = VISIBLE;
    img.crop(x, y, side, side)
}

fn main() {
    let mut opts = Options {
        device: None,
        logscale: false,
        max_rate: 120000.0,
        tx: Shades::of(parse_color("white").unwrap()),
        rx: Shades::of(parse_color("red").unwrap()),
        label: None,
        label_fg: WHITE,
        label_bg: BLACK,
    };
    let mut interval = 1.0;
    let iconlet = Iconlet::new("wnet").parse_args(
        "W:lx:t:r:L:F:B:i:",
        "[-l] [-W device] [-x maxrate] [-i interval]\n            \
         [-t txcolor] [-r rxcolor] [-L label] [-F labelfg] [-B labelbg]",
        |opt, val| {
            let color = || parse_color(val);
            match opt {
                'W' => opts.device = Some(val.to_owned()),
                'l' => opts.logscale = true,
                'L' => opts.label = Some(val.to_owned()),
                'x' => match val.parse::<u64>() {
                    Ok(n) if n > 0 => opts.max_rate = n as f64,
                    _ => return false,
                },
                'i' => match val.parse::<f64>() {
                    Ok(n) if (0.1..=3600.0).contains(&n) => interval = n,
                    _ => return false,
                },
                't' => match color() {
                    Some(c) => opts.tx = Shades::of(c),
                    None => return false,
                },
                'r' => match color() {
                    Some(c) => opts.rx = Shades::of(c),
                    None => return false,
                },
                'F' => match color() {
                    Some(c) => opts.label_fg = c,
                    None => return false,
                },
                'B' => match color() {
                    Some(c) => opts.label_bg = c,
                    None => return false,
                },
                _ => return false,
            }
            true
        },
    );

    let mut monitor = Monitor {
        device: opts.device.clone(),
        last: None,
    };
    let mut graph = Graph::new(if opts.label.is_some() { 34 } else { 43 });
    iconlet
        .interval(Duration::from_secs_f64(interval))
        .run(move || {
            let sample = monitor.sample();
            graph.push(&sample, &opts);
            Status {
                title: title(&sample),
                icon: face(&graph, &sample, &opts),
                tooltip: String::new(),
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Options {
        Options {
            device: None,
            logscale: false,
            max_rate: 1000.0,
            tx: Shades::of(WHITE),
            rx: Shades::of(0xFFFF_0000),
            label: None,
            label_fg: WHITE,
            label_bg: BLACK,
        }
    }

    fn sample(rx_rate: f64, tx_rate: f64) -> Sample {
        Sample {
            iface: Some("eth0".into()),
            rx_rate,
            tx_rate,
            rx_bytes: rx_rate as u64,
            tx_bytes: tx_rate as u64,
            rx: rx_rate > 0.0,
            tx: tx_rate > 0.0,
        }
    }

    fn column(g: &Graph) -> Vec<u32> {
        let w = g.img.width;
        (0..g.img.height)
            .map(|y| g.img.pixels[y * w + w - 1])
            .collect()
    }

    #[test]
    fn shades() {
        assert_eq!(
            Shades::of(0xFFFF_0000).0,
            [0xFFA3_0000, 0xFFCC_0000, 0xFFFF_0000]
        );
    }

    #[test]
    fn graph_columns() {
        let o = opts();
        let mut g = Graph::new(43);

        g.push(&sample(0.0, 0.0), &o);
        assert!(column(&g).iter().all(|&p| p == DARK_GREY));

        // Half rx: the bottom half is red, darkest at the base.
        g.push(&sample(500.0, 0.0), &o);
        let col = column(&g);
        let red: Vec<usize> = (0..43).filter(|&y| col[y] >> 16 & 0xFF > 0x50).collect();
        // y = trunc(42 - 43 * 0.5) = 20, as wmnet's int conversion does.
        assert_eq!(red, (20..43).collect::<Vec<_>>());
        assert_eq!(col[42], o.rx.0[0]);
        assert_eq!(col[20], o.rx.high());
        assert!(col[..20].iter().all(|&p| p == DARK_GREY));

        // Full tx and some rx: tx covers top to bottom, rx in front of it.
        g.push(&sample(250.0, 1000.0), &o);
        let col = column(&g);
        assert_eq!(col[0], o.tx.0[0]);
        assert_eq!(col[42], o.tx.high());
        g.push(&sample(1000.0, 250.0), &o);
        let col = column(&g);
        assert_eq!(col[0], o.rx.high());

        // Older columns scroll left.
        let w = g.img.width;
        assert_eq!(g.img.pixels[42 * w + w - 3], o.rx.0[0]);
    }

    #[test]
    fn logscale_shows_slow_traffic() {
        let mut o = opts();
        o.max_rate = 10_000_000.0;
        let mut g = Graph::new(43);
        let lit = |g: &Graph| column(g).iter().filter(|&&p| p != DARK_GREY).count();
        // 1% of the linear scale is barely a blip...
        g.push(&sample(100_000.0, 0.0), &o);
        assert!(lit(&g) <= 2);
        // ...but log10(1e5 / 1e7 * 1e4) / 4 = half of the log scale.
        o.logscale = true;
        g.push(&sample(100_000.0, 0.0), &o);
        assert_eq!(lit(&g), 23);
    }

    #[test]
    fn speedometer_formats() {
        let f = |r| speedometer(r);
        assert_eq!(f(99.0), None);
        assert_eq!(f(100.0).as_deref(), Some("100b/s"));
        assert_eq!(f(1234.0).as_deref(), Some("1.23k/s"));
        assert_eq!(f(12345.0).as_deref(), Some("12.3k/s"));
        assert_eq!(f(123456.0).as_deref(), Some("123k/s"));
        assert_eq!(f(1_000_000.0).as_deref(), Some("1.00M/s"));
        assert_eq!(f(12_345_678.0).as_deref(), Some("12.3M/s"));
        assert_eq!(f(118_000_000.0).as_deref(), Some("118M/s"));
        assert_eq!(f(2e9).as_deref(), Some("XXXX"));
    }

    #[test]
    fn titles() {
        assert_eq!(title(&sample(0.0, 0.0)), "eth0: ↓0 B/s ↑0 B/s");
        assert_eq!(title(&sample(1234.0, 999.0)), "eth0: ↓1.2 kB/s ↑999 B/s");
        assert_eq!(title(&sample(118e6, 123456.0)), "eth0: ↓118 MB/s ↑123 kB/s");
        assert_eq!(title(&Sample::default()), "No network");
    }

    #[test]
    fn faces() {
        let o = opts();
        let mut g = Graph::new(43);
        g.push(&sample(500.0, 200.0), &o);
        let busy = face(&g, &sample(500.0, 200.0), &o);
        assert_eq!((busy.width, busy.height), (56, 56));
        let idle = face(&g, &sample(0.0, 0.0), &o);
        assert_ne!(busy, idle);
        // The topbox and graph box are opaque; only the bottom row isn't.
        assert!(busy.pixels[..55 * 56].iter().all(|&p| p >> 24 == 0xFF));
        assert!(busy.pixels[55 * 56..].iter().all(|&p| p == 0));

        let mut o = opts();
        o.label = Some("eth0".into());
        let labelled = face(&Graph::new(34), &sample(0.0, 0.0), &o);
        assert!(labelled.pixels.iter().all(|&p| p >> 24 == 0xFF));
    }

    /// `WNET_DUMP=dir cargo test` writes some rendered faces as PAM files.
    #[test]
    fn dump() {
        let Ok(dir) = std::env::var("WNET_DUMP") else {
            return;
        };
        let wave = |i: usize, period: f64| ((i as f64 / period).sin() + 1.0) / 2.0;
        let mut o = opts();
        o.max_rate = 120000.0;
        let mut g = Graph::new(43);
        let mut last = sample(0.0, 0.0);
        for i in 0..60 {
            last = sample(120000.0 * wave(i, 6.0), 60000.0 * wave(i + 9, 4.0));
            g.push(&last, &o);
        }
        std::fs::write(
            format!("{dir}/net.pam"),
            face(&g, &last, &o).scaled(112, 112).to_pam(),
        )
        .unwrap();
        o.label = Some("wlp3s0".into());
        o.logscale = true;
        let mut g = Graph::new(34);
        for i in 0..60 {
            last = sample(
                300.0 * 10f64.powf(4.0 * wave(i, 7.0)),
                2000.0 * wave(i, 3.0),
            );
            g.push(&last, &o);
        }
        std::fs::write(
            format!("{dir}/net_label.pam"),
            face(&g, &last, &o).scaled(112, 112).to_pam(),
        )
        .unwrap();
    }
}

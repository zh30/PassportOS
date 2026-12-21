//! Deterministic cost of the shipped live-paint and kernel paths.
//!
//!   cargo test -p passport-core --test rsi_probe -- --ignored --nocapture
//!
//! Bytes and windows come from [`MeteredDraw`] plus one SPI window per
//! `fill` / `text` / `text_2x` (the same split `St7789::fill_rect` and
//! `draw_text` use). Host `Instant` is not printed.

use passport_core::api::{Draw, MeteredDraw, NullDraw};
use passport_core::board::{Key, LCD_H, LCD_W};
use passport_core::boo::{BooWorld, MobKind};
use passport_core::brick::BrickWorld;
use passport_core::compositor::{LIVE_SPI_BUDGET, Rect, STATUS_BAR_H, spi_time_us};
use passport_core::flap::{FlapWorld, Redraw};
use passport_core::input::ButtonEvent;
use passport_core::pitch::{PITCH_N, PitchBuf};
use passport_core::shell::Shell;
use passport_core::stack::StackWorld;
use passport_core::theme::Palette;
use passport_core::tune::TuneWorld;

fn vp() -> Rect {
    Rect {
        x: 0,
        y: STATUS_BAR_H,
        w: LCD_W,
        h: LCD_H - STATUS_BAR_H,
    }
}

struct WinCount {
    windows: u32,
}

impl Draw for WinCount {
    fn fill(&mut self, _r: Rect, _c: u16) {
        self.windows = self.windows.saturating_add(1);
    }
    fn text(&mut self, _x: u16, _y: u16, _s: &str, _fg: u16, _bg: u16) {
        self.windows = self.windows.saturating_add(1);
    }
    fn text_2x(&mut self, x: u16, y: u16, s: &str, fg: u16, bg: u16) {
        self.text(x, y, s, fg, bg);
    }
    fn clip(&self) -> Rect {
        vp()
    }
}

/// Pixels a later op overwrites. Same geometry the panel receives.
struct Overdraw {
    writes: Vec<u8>,
}

impl Overdraw {
    fn new() -> Self {
        Self {
            writes: vec![0u8; (LCD_W as usize) * (LCD_H as usize)],
        }
    }

    fn stamp(&mut self, x: u16, y: u16, w: u16, h: u16) {
        for row in y..y.saturating_add(h).min(LCD_H) {
            for col in x..x.saturating_add(w).min(LCD_W) {
                let i = row as usize * LCD_W as usize + col as usize;
                self.writes[i] = self.writes[i].saturating_add(1);
            }
        }
    }

    fn report(&self) -> (u32, u32) {
        let mut unique = 0u32;
        let mut total = 0u32;
        for &n in &self.writes {
            if n > 0 {
                unique += 1;
                total += u32::from(n);
            }
        }
        (unique.saturating_mul(2), total.saturating_mul(2))
    }
}

impl Draw for Overdraw {
    fn fill(&mut self, r: Rect, _c: u16) {
        self.stamp(r.x, r.y, r.w, r.h);
    }
    fn text(&mut self, x: u16, y: u16, s: &str, _fg: u16, _bg: u16) {
        let w = (s.len() as u16).saturating_mul(6);
        self.stamp(x, y, w, 8);
    }
    fn text_2x(&mut self, x: u16, y: u16, s: &str, _fg: u16, _bg: u16) {
        let w = (s.len() as u16).saturating_mul(12);
        self.stamp(x, y, w, 16);
    }
    fn clip(&self) -> Rect {
        vp()
    }
}

struct Cost {
    bytes: u32,
    windows: u32,
    unique: u32,
    written: u32,
}

fn measure(paint: impl Fn(&mut dyn Draw)) -> Cost {
    let mut n = NullDraw::new(vp());
    let mut m = MeteredDraw::new(&mut n);
    paint(&mut m);
    let bytes = m.spi_bytes();

    let mut wins = WinCount { windows: 0 };
    paint(&mut wins);

    let mut over = Overdraw::new();
    paint(&mut over);
    let (unique, written) = over.report();
    Cost {
        bytes,
        windows: wins.windows,
        unique,
        written,
    }
}

fn line(name: &str, c: &Cost) {
    let us = spi_time_us(c.bytes);
    let waste = c.written.saturating_sub(c.unique);
    println!(
        "{name} bytes={} windows={} spi_us={} unique={} written={} overdraw={} budget_ok={}",
        c.bytes,
        c.windows,
        us,
        c.unique,
        c.written,
        waste,
        c.bytes <= LIVE_SPI_BUDGET && us < 5_000
    );
}

fn flap_tick() -> Cost {
    let mut w = FlapWorld::new(1);
    w.flap();
    w.mark_painted();
    w.tick();
    assert_eq!(w.redraw(), Redraw::Live);
    measure(|d| w.paint(d, vp(), Redraw::Live, Palette::DARK))
}

fn flap_run_max() -> Cost {
    let mut w = FlapWorld::new(1);
    w.flap();
    w.mark_painted();
    let mut worst = Cost {
        bytes: 0,
        windows: 0,
        unique: 0,
        written: 0,
    };
    let mut n = 0u32;
    for _ in 0..120 {
        if w.redraw() == Redraw::None {
            break;
        }
        let live = w.redraw() == Redraw::Live;
        if live {
            let c = measure(|d| w.paint(d, vp(), Redraw::Live, Palette::DARK));
            n += 1;
            if c.bytes > worst.bytes {
                worst = c;
            }
        }
        w.mark_painted();
        w.tick();
        if w.state != passport_core::flap::FlapState::Playing && !live {
            break;
        }
    }
    println!("flap_run frames={n}");
    worst
}

fn stack_tick() -> Cost {
    let mut w = StackWorld::new(1);
    w.drop();
    w.mark_painted();
    w.tick();
    assert_eq!(w.redraw(), Redraw::Live);
    measure(|d| w.paint(d, vp(), Redraw::Live, Palette::DARK))
}

fn brick_tick() -> Cost {
    let mut w = BrickWorld::new();
    w.input(ButtonEvent::Press(Key::Ok));
    w.mark_painted();
    w.tick();
    assert_eq!(w.redraw(), Redraw::Live);
    measure(|d| w.paint(d, vp(), Redraw::Live, Palette::DARK))
}

fn brick_run_max() -> Cost {
    let mut w = BrickWorld::new();
    w.input(ButtonEvent::Press(Key::Ok));
    w.mark_painted();
    let mut worst = Cost {
        bytes: 0,
        windows: 0,
        unique: 0,
        written: 0,
    };
    let mut n = 0u32;
    for _ in 0..400 {
        w.tick();
        if w.redraw() != Redraw::Live {
            w.mark_painted();
            if w.state != passport_core::brick::BrickState::Playing {
                break;
            }
            continue;
        }
        let c = measure(|d| w.paint(d, vp(), Redraw::Live, Palette::DARK));
        n += 1;
        if c.bytes > worst.bytes {
            worst = c;
        }
        w.mark_painted();
    }
    println!("brick_run frames={n}");
    worst
}

fn boo_tick() -> Cost {
    let mut w = BooWorld::new(1);
    w.start();
    w.place(120, 0, MobKind::Ghost);
    w.mark_painted();
    w.tick();
    assert_eq!(w.redraw(), Redraw::Live);
    measure(|d| w.paint(d, vp(), Redraw::Live, Palette::DARK))
}

fn boo_run_max() -> Cost {
    let mut w = BooWorld::new(1);
    w.start();
    w.place(200, 0, MobKind::Ghost);
    w.mark_painted();
    let mut worst = Cost {
        bytes: 0,
        windows: 0,
        unique: 0,
        written: 0,
    };
    let mut n = 0u32;
    for _ in 0..80 {
        w.tick();
        if w.redraw() != Redraw::Live {
            break;
        }
        let c = measure(|d| w.paint(d, vp(), Redraw::Live, Palette::DARK));
        n += 1;
        if c.bytes > worst.bytes {
            worst = c;
        }
        w.mark_painted();
    }
    println!("boo_run frames={n}");
    worst
}

fn tune_tick() -> Cost {
    let mut w = TuneWorld::new();
    w.feed_hz(110);
    w.mark_painted();
    w.feed_hz(112);
    assert_eq!(w.redraw(), Redraw::Live);
    measure(|d| w.paint(d, vp(), Redraw::Live, Palette::DARK))
}

fn kernel_feed() {
    let mut pcm = Vec::with_capacity(1024 * 4);
    for i in 0..1024 {
        let t = i as f32 / 16_000.0;
        let s = (t * 440.0 * std::f32::consts::TAU).sin();
        let v = (s * 8000.0) as i16;
        pcm.extend_from_slice(&v.to_le_bytes());
        pcm.extend_from_slice(&0i16.to_le_bytes());
    }
    let mut buf = PitchBuf::new();
    buf.push_pcm16_le_auto(&pcm);
    let hz = buf.hz();
    // Deterministic work: lags searched is not exposed; report the shipped
    // result and how many PCM samples one feed keeps (the call under test).
    let mut sh = Shell::new();
    sh.mic_begin();
    sh.feed_pcm(&pcm);
    println!(
        "kernel feed_pcm samples_kept={} pitch_n={} amdf_hz={:?} shell_hz={}",
        buf.len(),
        PITCH_N,
        hz,
        sh.mic_hz()
    );
}

/// Tune live paint before this pass: 160×12 plate + a stationary needle
/// erase/redraw + the glyph run. Metered on `TuneWorld::paint`.
const TUNE_LIVE_BYTES_BEFORE: u32 = 5984;
const TUNE_LIVE_WINDOWS_BEFORE: u32 = 5;

struct Split {
    fills: u32,
    texts: u32,
    max_fill: u32,
    bytes: u32,
}

fn split_paint(paint: impl Fn(&mut dyn Draw)) -> Split {
    struct Log {
        fills: u32,
        texts: u32,
        max_fill: u32,
        pixels: u32,
    }
    impl Draw for Log {
        fn fill(&mut self, r: Rect, _c: u16) {
            self.fills = self.fills.saturating_add(1);
            let area = u32::from(r.w).saturating_mul(u32::from(r.h));
            if area > self.max_fill {
                self.max_fill = area;
            }
            self.pixels = self.pixels.saturating_add(area);
        }
        fn text(&mut self, _x: u16, _y: u16, s: &str, _fg: u16, _bg: u16) {
            self.texts = self.texts.saturating_add(1);
            self.pixels = self
                .pixels
                .saturating_add((s.len() as u32).saturating_mul(6 * 8));
        }
        fn text_2x(&mut self, x: u16, y: u16, s: &str, fg: u16, bg: u16) {
            self.text(x, y, s, fg, bg);
        }
        fn clip(&self) -> Rect {
            vp()
        }
    }
    let mut log = Log {
        fills: 0,
        texts: 0,
        max_fill: 0,
        pixels: 0,
    };
    paint(&mut log);
    Split {
        fills: log.fills,
        texts: log.texts,
        max_fill: log.max_fill,
        bytes: log.pixels.saturating_mul(2),
    }
}

fn assert_sprite(name: &str, c: &Cost) {
    let playfield = u32::from(LCD_W) * u32::from(LCD_H - STATUS_BAR_H);
    assert!(c.bytes > 0, "{name} live paint submitted no pixels");
    assert!(c.windows > 0, "{name} live paint opened no SPI window");
    assert!(
        c.bytes <= LIVE_SPI_BUDGET,
        "{name} live {0} over {LIVE_SPI_BUDGET}",
        c.bytes
    );
    let us = spi_time_us(c.bytes);
    assert!(us < 5_000, "{name} SPI {us} us does not fit a 5 ms sample");
    assert!(c.written / 2 < playfield, "{name} wrote a playfield wipe");
}

#[test]
fn tune_live_paint_is_cheaper_than_the_plate() {
    let tune = tune_tick();
    assert_sprite("tune", &tune);
    assert!(
        tune.bytes < TUNE_LIVE_BYTES_BEFORE,
        "tune live {} B is back at the plate baseline {TUNE_LIVE_BYTES_BEFORE}",
        tune.bytes
    );
    assert!(
        tune.windows < TUNE_LIVE_WINDOWS_BEFORE,
        "tune live windows {} multiplied past {TUNE_LIVE_WINDOWS_BEFORE}",
        tune.windows
    );
    let detail = split_paint(|d| {
        let mut w = TuneWorld::new();
        w.feed_hz(110);
        w.mark_painted();
        w.feed_hz(112);
        w.paint(d, vp(), Redraw::Live, Palette::DARK);
    });
    assert_eq!(detail.bytes, tune.bytes);
    assert!(detail.texts >= 1, "readout glyphs were not submitted");
    assert!(
        detail.max_fill < 160 * 12,
        "a fill of {} px is the old 160x12 plate",
        detail.max_fill
    );

    // Needle actually moves: still a sprite, still under the old frame.
    let moved = split_paint(|d| {
        let mut w = TuneWorld::new();
        w.feed_hz(82);
        w.mark_painted();
        w.feed_hz(90);
        w.paint(d, vp(), Redraw::Live, Palette::DARK);
    });
    assert!(moved.fills >= 1, "moving needle submitted no rect");
    assert!(moved.texts >= 1, "moving needle dropped the readout");
    assert!(moved.bytes > 0);
    assert!(moved.bytes < TUNE_LIVE_BYTES_BEFORE);
    assert!(moved.bytes <= LIVE_SPI_BUDGET);
    assert!(spi_time_us(moved.bytes) < 5_000);
    assert!(moved.fills + moved.texts <= TUNE_LIVE_WINDOWS_BEFORE);

    // Shorter line must clear the old glyphs without the 160×12 plate.
    let shrink = split_paint(|d| {
        let mut w = TuneWorld::new();
        w.feed_hz(82);
        w.mark_painted();
        w.feed_hz(0);
        w.paint(d, vp(), Redraw::Live, Palette::DARK);
    });
    assert!(shrink.fills >= 1, "shorter readout left the old glyphs");
    assert!(shrink.texts >= 1);
    assert!(shrink.max_fill < 160 * 12);
    assert!(shrink.bytes < TUNE_LIVE_BYTES_BEFORE);
    assert!(shrink.bytes <= LIVE_SPI_BUDGET);

    assert_sprite("flap", &flap_tick());
    assert_sprite("stack", &stack_tick());
    assert_sprite("brick", &brick_tick());
    assert_sprite("boo", &boo_tick());

    let mut pcm = Vec::with_capacity(1024 * 4);
    for i in 0..1024 {
        let t = i as f32 / 16_000.0;
        let s = (t * 440.0 * std::f32::consts::TAU).sin();
        let v = (s * 8000.0) as i16;
        pcm.extend_from_slice(&v.to_le_bytes());
        pcm.extend_from_slice(&0i16.to_le_bytes());
    }
    let mut buf = PitchBuf::new();
    buf.push_pcm16_le_auto(&pcm);
    let hz = buf.hz().expect("amdf");
    let mut sh = Shell::new();
    sh.mic_begin();
    sh.feed_pcm(&pcm);
    assert_eq!(sh.mic_hz(), hz, "shell feed_pcm drifted from PitchBuf::hz");
}

#[test]
#[ignore]
fn rsi_cost_probe() {
    println!(
        "LIVE_SPI_BUDGET={LIVE_SPI_BUDGET} budget_us={}",
        spi_time_us(LIVE_SPI_BUDGET)
    );
    line("flap_tick", &flap_tick());
    line("flap_run_max", &flap_run_max());
    line("stack_tick", &stack_tick());
    line("brick_tick", &brick_tick());
    line("brick_run_max", &brick_run_max());
    line("boo_tick", &boo_tick());
    line("boo_run_max", &boo_run_max());
    line("tune_tick", &tune_tick());
    kernel_feed();
}

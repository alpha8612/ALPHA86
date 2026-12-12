use crate::assets::*;
use crate::bootanim::WINDINGS;
use crate::gfx::{Align, Gfx, LINE, RED, SUB, TEXT};
use crate::panel::Panel;
use crate::text::Buf;
use crate::v;
use crate::widgets::{fit, hint_bar};

const BOOT_BG: u16 = 0x0000;
const BOOT_GREEN: u16 = 0x07E0;
const BOOT_SUB: u16 = 0x05E0;

#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Pending,
    Ok,
    Off,
    Fail,
}

#[derive(Clone, Copy)]
pub struct Check {
    pub label: &'static str,
    pub value: &'static str,
    pub state: State,
}

#[derive(Clone, Copy, Default)]
pub struct Owner<'a> {
    pub name: &'a [u8],
    pub phone: &'a [u8],
    pub email: &'a [u8],
    pub email_more: &'a [u8],
}

impl Owner<'_> {
    pub fn email<'b>(&self, buf: &'b mut [u8; 48]) -> &'b [u8] {
        let (a, b) = (&self.email[..self.email.len().min(48)], self.email_more);
        let b = &b[..b.len().min(48 - a.len())];
        buf[..a.len()].copy_from_slice(a);
        buf[a.len()..a.len() + b.len()].copy_from_slice(b);
        &buf[..a.len() + b.len()]
    }
}

pub struct BootInfo<'a> {
    pub version: &'a str,
    pub callsign: Option<&'a [u8]>,
    pub line: Option<&'a [u8]>,
    pub owner: Option<Owner<'a>>,
    pub checks: &'a [Check],
    pub note: Option<&'a [u8]>,
}

const COL: i32 = 216;
pub const LOGO_MS: u32 = 1500;
pub const CARD_MS: u32 = 8000;
pub const CHECKS_MS: u32 = 5000;
pub const ANIM_MS: u32 = 1300;
pub const FLASH_AT: u32 = 100 + WINDINGS as u32 * 25 + 180;

fn upper(call: &[u8], out: &mut [u8; 16]) -> usize {
    let n = call.len().min(out.len());
    for (d, s) in out.iter_mut().zip(call) {
        *d = s.to_ascii_uppercase();
    }
    n
}

pub fn draw(lcd: &mut impl Panel, b: &BootInfo) {
    paint_at(lcd, b, true, None);
}

pub fn update(lcd: &mut impl Panel, b: &BootInfo) {
    paint_at(lcd, b, false, None);
}

pub fn shows_card(b: &BootInfo) -> bool {
    b.owner.is_some() && !b.checks.iter().any(|c| c.state == State::Fail)
}

pub fn draw_at(lcd: &mut impl Panel, b: &BootInfo, t: u32) {
    paint_at(lcd, b, true, Some(t));
}

pub fn frame(lcd: &mut impl Panel, b: &BootInfo, _t: u32) {
    if !shows_card(b) {
        draw_spade(lcd, 64, 28);
        lcd.text4_aligned(120, 188, Align::Center, b"ALPHA86", &WORD_40, BOOT_GREEN, BOOT_BG);
    }
}

pub fn ends(t: u32, card: bool, done: bool, skip: bool, animating: bool) -> bool {
    let least = if card { CARD_MS } else { LOGO_MS };
    (done && (t >= least || skip) && !animating) || (!done && t >= CHECKS_MS) || t >= least.max(CHECKS_MS)
}

fn draw_spade(lcd: &mut dyn Panel, x0: i32, y0: i32) {
    lcd.fill(x0, y0, 112, 112, BOOT_BG);
    let cx = x0 + 56;
    for dy in 0..42 {
        let hw = (dy * 40) / 42;
        lcd.fill(cx - hw, y0 + 12 + dy, hw * 2 + 1, 1, BOOT_GREEN);
    }
    for dy in -21..=21 {
        for dx in -21..=21 {
            if dx * dx + dy * dy <= 441 {
                lcd.fill(cx - 20 + dx, y0 + 58 + dy, 1, 1, BOOT_GREEN);
                lcd.fill(cx + 20 + dx, y0 + 58 + dy, 1, 1, BOOT_GREEN);
            }
        }
    }
    for dy in 0..30 {
        let hw = 3 + (dy * 13) / 30;
        lcd.fill(cx - hw, y0 + 68 + dy, hw * 2 + 1, 1, BOOT_GREEN);
    }
}

fn paint_at(lcd: &mut impl Panel, b: &BootInfo, full: bool, _t: Option<u32>) {
    let failed = b.checks.iter().find(|c| c.state == State::Fail);
    if let (Some(o), None) = (b.owner, failed) {
        return card(lcd, b, &o, full);
    }
    if full {
        lcd.fill(0, 0, 240, 320, BOOT_BG);
        draw_spade(lcd, 64, 28);
        lcd.text4_aligned(120, 188, Align::Center, b"ALPHA86", &WORD_40, BOOT_GREEN, BOOT_BG);
        lcd.text4_aligned(120, 209, Align::Center, b"v2", &UI_12, BOOT_SUB, BOOT_BG);
        if let Some(l) = b.line {
            lcd.text4_aligned(120, 243, Align::Center, fit(l, &UI_15B, COL), &UI_15B, BOOT_GREEN, BOOT_BG);
        }
    }
    let mut line = Buf::<31>::new();
    let (text, col): (&[u8], u16) = if let Some(c) = failed {
        (v!(line, "{}: {}", c.label, if c.value.is_empty() { "failed" } else { c.value }), RED)
    } else {
        (b.note.unwrap_or(b""), BOOT_SUB)
    };
    let st1 = crate::widgets::st(&UI_12, col, BOOT_BG, Align::Center);
    crate::widgets::field(lcd, 0, 240, 276, 298, 290, text, &st1);
    let more: &[u8] = if failed.is_some() { b"Any key: continue" } else { b"Press # for help" };
    let st2 = crate::widgets::st(&UI_12, BOOT_SUB, BOOT_BG, Align::Center);
    crate::widgets::field(lcd, 0, 240, 298, 320, 308, more, &st2);
}

fn card(lcd: &mut impl Panel, b: &BootInfo, o: &Owner, full: bool) {
    let bg = crate::gfx::BG;
    if full {
        lcd.fill(0, 0, 240, 320, bg);
        lcd.text4(12, 32, b"THIS RADIO BELONGS TO", &UI_12, SUB, bg);
        if let Some(call) = b.callsign {
            let mut up = [0u8; 16];
            let k = upper(call, &mut up);
            lcd.text4(12, 66, fit(&up[..k], &NAME_26, COL), &NAME_26, TEXT, bg);
        }
        lcd.text4(12, 93, fit(o.name, &UI_12B, COL), &UI_12B, TEXT, bg);
        let mut buf = [0u8; 48];
        let email = o.email(&mut buf);
        if !o.phone.is_empty() || !email.is_empty() {
            lcd.fill(12, 113, COL, 1, LINE);
            lcd.text4(12, 137, b"IF FOUND, PLEASE CONTACT", &UI_12, SUB, bg);
            let (e1, e2) = crate::widgets::two_lines(email, &UI_12B, COL);
            let mut y = 155;
            for line in [o.phone, e1, e2].into_iter().filter(|l| !l.is_empty()) {
                lcd.text4(12, y, fit(line, &UI_12B, COL), &UI_12B, TEXT, bg);
                y += 17;
            }
        }
        lcd.text4(12, 277, b"ALPHA86", &UI_12B, TEXT, bg);
        hint_bar(lcd, &[("Any key", "skip"), ("", "Set in Console")]);
    }
    let x = 12 + crate::gfx::text4_width(b"ALPHA86", &UI_12B);
    let status: &[u8] = b.note.unwrap_or(b"");
    let right = 228 - crate::gfx::text4_width(status, &UI_12);
    let st_l = crate::widgets::st(&UI_12, SUB, bg, Align::Left);
    crate::widgets::field(lcd, x + 6, 222 - x, 265, 281, 277, fit(b"v2", &UI_12, right - x - 8), &st_l);
    crate::widgets::field(lcd, right, 228 - right, 265, 281, 277, status, &st_l);
}

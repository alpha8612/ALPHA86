//! The boot screen: logo, wordmark, version and callsign, nothing else while the start-up is quick (BOOT-9,
//! decision 215: no progress bar, no "Self-test n of m"); a step that takes long gets one line naming it ([`BootInfo::note`]).
//! A failed check shows on the same screen, in red, naming the check; the radio then waits for a key (BOOT-10).
//! With the boot screen set to the owner card (MENU 0 7 3 3, SETUP-11), the card fills the screen instead and
//! the wordmark, version and self-test shrink to its bottom line (BootC mock-up, less its small logo); a failed
//! check still shows the logo screen, as the failure matters more.
use crate::assets::*;
use crate::bootanim::WINDINGS;
use crate::gfx::{Align, LINE, RED, SUB, TEXT};
use crate::panel::Panel;
use crate::text::Buf;
use crate::v;
use crate::widgets::{fit, hint_bar};

const BOOT_BG: u16 = 0x0000;    // Pure black (RGB565)
const BOOT_GREEN: u16 = 0x07E0; // Crisp green (RGB565)
const BOOT_SUB: u16 = 0x05E0;   // Slightly softer green for version/status lines (RGB565)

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

/// The owner card's lines (SETUP-11): user data, any bytes. Characters the fonts lack draw as '?', and a line
/// too long for the screen is cut; the e-mail (up to 40 characters, ferrite#378) takes two lines when it needs them.
#[derive(Clone, Copy, Default)]
pub struct Owner<'a> {
    pub name: &'a [u8],
    pub phone: &'a [u8],
    /// The e-mail's first part and the rest (stored apart), shown as one.
    pub email: &'a [u8],
    pub email_more: &'a [u8],
}

impl Owner<'_> {
    /// The e-mail whole, into `buf`.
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
    /// The owner's callsign, on the owner card; None until one is set.
    pub callsign: Option<&'a [u8]>,
    /// The logo screen's line under the version: Power-on message (0 7 3 2) gives the callsign, a text or None.
    pub line: Option<&'a [u8]>,
    /// The owner card, when the boot screen is set to it (MENU 0 7 3 3); None: the logo.
    pub owner: Option<Owner<'a>>,
    pub checks: &'a [Check],
    /// A slow step's line ("Checking GPS…", "Installing SSB patch"); None: the status line stays empty.
    pub note: Option<&'a [u8]>,
}

/// The text column's width, 12 px margins.
const COL: i32 = 216;

/// The callsign in capitals (SETUP-12), at most 16 characters.
fn upper(call: &[u8], out: &mut [u8; 16]) -> usize {
    let n = call.len().min(out.len());
    for (d, s) in out.iter_mut().zip(call) {
        *d = s.to_ascii_uppercase();
    }
    n
}

/// Full screen.
pub fn draw(lcd: &mut impl Panel, b: &BootInfo) {
    paint(lcd, b, true)
}

/// Only what the self-test changes: the bar and the status line (the logo, wordmark and card stay).
pub fn update(lcd: &mut impl Panel, b: &BootInfo) {
    paint(lcd, b, false)
}

/// Whether `b` shows the owner card (the logo screen otherwise): a change needs [`draw`].
pub fn shows_card(b: &BootInfo) -> bool {
    b.owner.is_some() && !b.checks.iter().any(|c| c.state == State::Fail)
}

/// BOOT-18: [`draw`] with the logo and the wordmark as the animation has them `t` ms in.
pub fn draw_at(lcd: &mut impl Panel, b: &BootInfo, t: u32) {
    paint_at(lcd, b, true, Some(t))
}

/// BOOT-18: one frame of the animation, `t` ms in.
pub fn frame(lcd: &mut impl Panel, b: &BootInfo, t: u32) {
    if !shows_card(b) {
        anim(lcd, t)
    }
}

/// BOOT-9: the logo screen shows at least this long, ms.
pub const LOGO_MS: u32 = 1500;
/// BOOT-9 (decision 531, #268): the owner card shows at least this long, ms (any key skips it).
pub const CARD_MS: u32 = 8000;
/// BOOT-9: a check still pending this long, ms, counts as failed.
pub const CHECKS_MS: u32 = 5000;

/// BOOT-9: whether the boot screen ends `t` ms in.
pub fn ends(t: u32, card: bool, done: bool, skip: bool, animating: bool) -> bool {
    let least = if card { CARD_MS } else { LOGO_MS };
    (done && (t >= least || skip) && !animating) || (!done && t >= CHECKS_MS) || t >= least.max(CHECKS_MS)
}

pub const ANIM_MS: u32 = 1300;
const FILL_AT: u32 = 100;
const FILL_MS: u32 = 25;
pub const FLASH_AT: u32 = FILL_AT + WINDINGS as u32 * FILL_MS + 180;

/// Draws a crisp green Ace of Spades (112x112 box) on a black background using Panel::fill.
fn draw_spade(lcd: &mut dyn Panel, x0: i32, y0: i32) {
    lcd.fill(x0, y0, 112, 112, BOOT_BG);
    let cx = x0 + 56;

    // 1. Top pointed triangle of the spade (y: 12..54)
    for dy in 0..42 {
        let half_w = (dy * 40) / 42;
        lcd.fill(cx - half_w, y0 + 12 + dy, half_w * 2 + 1, 1, BOOT_GREEN);
    }

    // 2. Two rounded lower lobes (centered at cx - 20 and cx + 20, y = 58, radius = 21)
    let r = 21i32;
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r * r {
                lcd.fill(cx - 20 + dx, y0 + 58 + dy, 1, 1, BOOT_GREEN);
                lcd.fill(cx + 20 + dx, y0 + 58 + dy, 1, 1, BOOT_GREEN);
            }
        }
    }

    // 3. Spade stem at the bottom (y: 68..98)
    for dy in 0..30 {
        let half_w = 3 + (dy * 13) / 30;
        lcd.fill(cx - half_w, y0 + 68 + dy, half_w * 2 + 1, 1, BOOT_GREEN);
    }
}

/// Draws the custom Alpha86 green spade logo and wordmark.
#[inline(never)]
fn anim(lcd: &mut dyn Panel, _t: u32) {
    draw_spade(lcd, 64, 28);
    lcd.text4_aligned(120, 188, Align::Center, b"ALPHA86", &WORD_40, BOOT_GREEN, BOOT_BG);
}

/// The still logo.
#[inline(never)]
fn still_logo(lcd: &mut dyn Panel) {
    draw_spade(lcd, 64, 28);
}

fn paint(lcd: &mut impl Panel, b: &BootInfo, full: bool) {
    paint_at(lcd, b, full, None)
}

fn paint_at(lcd: &mut impl Panel, b: &BootInfo, full: bool, t: Option<u32>) {
    let n = b.checks.len() as i32;
    let done = b.checks.iter().filter(|c| c.state != State::Pending).count() as i32;
    let failed = b.checks.iter().find(|c| c.state == State::Fail);
    if let (Some(o), None) = (b.owner, failed) {
        return card(lcd, b, &o, done, n, full);
    }
    if full {
        lcd.fill(0, 0, 240, 320, BOOT_BG);
        if let Some(t) = t {
            anim(lcd, t);
        } else {
            still_logo(lcd);
            lcd.text4_aligned(120, 188, Align::Center, b"ALPHA86", &WORD_40, BOOT_GREEN, BOOT_BG);
        }
        lcd.text4_aligned(120, 209, Align::Center, b"v2", &UI_12, BOOT_SUB, BOOT_BG);
        if let Some(l) = b.line {
            lcd.text4_aligned(120, 243, Align::Center, fit(l, &UI_15B, COL), &UI_15B, BOOT_GREEN, BOOT_BG);
        }
    }
    let _ = (done, n);
    let mut line = Buf::<31>::new();
    let (text, col): (&[u8], u16) = if let Some(c) = failed {
        (v!(line, "{}: {}", c.label, if c.value.is_empty() { "failed" } else { c.value }), RED)
    } else {
        (b.note.unwrap_or(b""), BOOT_SUB)
    };
    crate::widgets::field(lcd, 0, 240, 276, 298, 290, text, &crate::widgets::st(&UI_12, col, BOOT_BG, Align::Center));
    let more: &[u8] = if failed.is_some() { b"Any key: continue" } else { b"Press # for help" };
    crate::widgets::field(lcd, 0, 240, 298, 320, 308, more, const { &crate::widgets::st(&UI_12, BOOT_SUB, BOOT_BG, Align::Center) });
}

/// The owner card (D13, BootC mock-up): who owns the radio and how to reach them.
fn card(lcd: &mut impl Panel, b: &BootInfo, o: &Owner, done: i32, n: i32, full: bool) {
    if full {
        card_static(lcd, b, o);
    }
    let x = 12 + crate::gfx::text4_width(b"ALPHA86", &UI_12B);
    let _ = (done, n);
    let status: &[u8] = b.note.unwrap_or(b"");
    let right = 228 - crate::gfx::text4_width(status, &UI_12);
    crate::widgets::field(lcd, x + 6, 222 - x, 265, 281, 277, fit(b"v2", &UI_12, right - x - 8), const { &crate::widgets::st(&UI_12, SUB, crate::gfx::BG, Align::Left) });
    crate::widgets::field(lcd, right, 228 - right, 265, 281, 277, status, const { &crate::widgets::st(&UI_12, SUB, crate::gfx::BG, Align::Left) });
}

/// The card's fixed part: drawn once.
fn card_static(lcd: &mut impl Panel, b: &BootInfo, o: &Owner) {
    let bg = crate::gfx::BG;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fb::FrameBuffer;

    fn count(fb: &FrameBuffer, y0: i32, y1: i32, c: u16) -> usize {
        (y0..y1).flat_map(|y| (0..240).map(move |x| (x, y))).filter(|&(x, y)| fb.at(x, y) == c).count()
    }

    fn info<'a>(owner: Option<Owner<'a>>, checks: &'a [Check]) -> BootInfo<'a> {
        BootInfo { version: "v2", callsign: Some(b"va7fer"), line: Some(b"Hello"), owner, checks, note: None }
    }

    #[test]
    fn the_owner_card_shows_8_s_unless_a_key_skips_it() {

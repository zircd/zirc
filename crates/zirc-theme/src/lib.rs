//! zirc's look, the same in every app: colours by role for dark and light, type, the design
//! system's scales ([`Design`]), and the font files, Inter for the UI and JetBrains Mono for
//! code. It's declared once, in `tokens.json`, and everything else derives from it:
//! [`Theme`], [`Type`] and [`Design`] here, the web stylesheet ([`css`], checked in as
//! `zirc-theme.css`), and the iOS and Android apps' files, which their `theme_files.rs`
//! write from these.
//!
//! The fonts ship as files ([`fonts`]), so no app or page fetches them from anyone else.

use std::fmt::Write as _;
use std::sync::LazyLock;

use serde::Deserialize;

/// The tokens everything derives from.
pub const TOKENS: &str = include_str!("../tokens.json");

/// The web stylesheet as checked in, which [`css`] generates.
pub const CSS: &str = include_str!("../zirc-theme.css");

/// zirc's frame, laid out on [`CSS`]'s tokens: a ruled frame with a rail's card down its left,
/// its parts down its right, a part's label and its head on the wash. Hand-written, as it's a
/// layout and no token: zirc.dev's pages and CI's load it after the theme.
pub const FRAME_CSS: &str = include_str!("../zirc-frame.css");

/// JetBrains Mono, the `mono` role, and Inter, the `ui` role, both under the SIL Open Font
/// License ([`fonts::LICENCE`], [`fonts::UI_LICENCE`]).
pub mod fonts {
    /// Upright, every weight: a variable font.
    pub const MONO: &[u8] = include_bytes!("../fonts/JetBrainsMono-Variable.ttf");
    /// Italic, every weight: a variable font.
    pub const MONO_ITALIC: &[u8] = include_bytes!("../fonts/JetBrainsMono-Italic-Variable.ttf");
    /// Upright and italic, one file per weight, for text systems that pick a weight by
    /// choosing a file rather than varying a variable font: regular, bold
    /// and italic. JetBrains Mono 2.304, as the variable fonts are.
    pub const STATIC: [&[u8]; 3] = [
        include_bytes!("../fonts/JetBrainsMono-Regular.ttf"),
        include_bytes!("../fonts/JetBrainsMono-Bold.ttf"),
        include_bytes!("../fonts/JetBrainsMono-Italic.ttf"),
    ];
    /// The licence, which goes wherever the fonts do.
    pub const LICENCE: &str = include_str!("../fonts/OFL.txt");
    /// The web's fonts, in `fonts/` beside the stylesheet: file, weight, style and the TTF
    /// whose characters it has (Medium's are the variable font's, as it has no static TTF).
    pub const WEB: [(&str, u16, &str, &[u8]); 4] = [
        ("JetBrainsMono-Regular.woff2", 400, "normal", STATIC[0]),
        ("JetBrainsMono-Medium.woff2", 500, "normal", MONO),
        ("JetBrainsMono-Bold.woff2", 700, "normal", STATIC[1]),
        ("JetBrainsMono-Italic.woff2", 400, "italic", STATIC[2]),
    ];
    /// Inter 4.1, the `ui` role ([`crate::Design::ui_family`]), one file per weight:
    /// regular, medium, semibold, bold and italic. The phones use their
    /// system font instead, at the same sizes.
    pub const UI_STATIC: [&[u8]; 5] = [
        include_bytes!("../fonts/Inter-Regular.ttf"),
        include_bytes!("../fonts/Inter-Medium.ttf"),
        include_bytes!("../fonts/Inter-SemiBold.ttf"),
        include_bytes!("../fonts/Inter-Bold.ttf"),
        include_bytes!("../fonts/Inter-Italic.ttf"),
    ];
    /// Inter's licence, which goes wherever its files do.
    pub const UI_LICENCE: &str = include_str!("../fonts/Inter-OFL.txt");
    /// Inter for the web, in `fonts/` beside the stylesheet: file, weight, style and its TTF.
    pub const UI_WEB: [(&str, u16, &str, &[u8]); 5] = [
        ("Inter-Regular.woff2", 400, "normal", UI_STATIC[0]),
        ("Inter-Medium.woff2", 500, "normal", UI_STATIC[1]),
        ("Inter-SemiBold.woff2", 600, "normal", UI_STATIC[2]),
        ("Inter-Bold.woff2", 700, "normal", UI_STATIC[3]),
        ("Inter-Italic.woff2", 400, "italic", UI_STATIC[4]),
    ];

    /// What a page in English or another Western European language draws, as a CSS
    /// `unicode-range`: Google Fonts' latin set, with the arrows, box drawing, shapes, ✓ ✗ and
    /// ❮ ❯ zirc's pages and chat draw too. A web font is served as two files,
    /// `<name>-latin.woff2` with these and `<name>-rest.woff2` with the rest of what it has
    /// ([`rest`]), and a browser fetches the rest only for a page that draws one of them:
    /// Inter's latin is 32 KB of its 111. `bin/web_fonts.py` cuts the files, reading the
    /// ranges from the stylesheet.
    pub const LATIN: &str = "U+0000-00FF, U+0131, U+0152-0153, U+02BB-02BC, U+02C6, U+02DA, \
                             U+02DC, U+0304, U+0308, U+0329, U+2000-206F, U+20AC, U+2122, \
                             U+2190-21FF, U+2212, U+2215, U+2500-25FF, U+2713, U+2717, \
                             U+276E-276F, U+FEFF, U+FFFD";

    /// The characters `ttf` has that [`LATIN`] leaves out, as a `unicode-range`. Only what
    /// it has: a range reaching past it, over emoji say, would have a browser fetch the file
    /// for a 👍 it can't draw.
    ///
    /// # Panics
    ///
    /// If `ttf` isn't a font with a Unicode cmap, or [`LATIN`] isn't hex: neither is so, which
    /// the stylesheet's test reads.
    #[must_use]
    pub fn rest(ttf: &[u8]) -> String {
        let latin = latin();
        let face = ttf_parser::Face::parse(ttf, 0).expect("a font");
        let mut has = std::collections::BTreeSet::new();
        for table in face.tables().cmap.expect("a cmap").subtables {
            if table.is_unicode() {
                table.codepoints(|c| {
                    if !latin.iter().any(|&(start, end)| (start..=end).contains(&c)) {
                        has.insert(c);
                    }
                });
            }
        }
        let mut ranges: Vec<(u32, u32)> = Vec::new();
        for c in has {
            match ranges.last_mut() {
                Some((_, end)) if *end + 1 == c => *end = c,
                _ => ranges.push((c, c)),
            }
        }
        ranges
            .into_iter()
            .map(|(start, end)| {
                if start == end {
                    format!("U+{start:04X}")
                } else {
                    format!("U+{start:04X}-{end:04X}")
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// [`LATIN`]'s ranges, first and last code point.
    fn latin() -> Vec<(u32, u32)> {
        LATIN
            .split(',')
            .map(|range| {
                let range = range.trim().trim_start_matches("U+");
                let (start, end) = range.split_once('-').unwrap_or((range, range));
                let hex = |digits| u32::from_str_radix(digits, 16).expect("LATIN is hex");
                (hex(start), hex(end))
            })
            .collect()
    }
}

/// zirc's macOS app icons on Apple's template, a rounded square in the tile's blue with the
/// braid in the middle, with its shadow, 16 to 1024 px at 1x and 2x: `art/icons/zirc-<variant>.icns`; and the iOS app
/// icon; as bytes, for an app bundle built from the crate.
pub mod icons {
    /// On the dark ground: the default.
    pub const DARK_ICNS: &[u8] = include_bytes!("../art/icons/zirc-dark.icns");
    /// On the light ground.
    pub const LIGHT_ICNS: &[u8] = include_bytes!("../art/icons/zirc-light.icns");
    /// In greys, for macOS's tinted icon style.
    pub const TINTED_ICNS: &[u8] = include_bytes!("../art/icons/zirc-tinted.icns");
    /// The iOS app icon, 1024 px: the tile's blue to every edge with the braid in the middle, as
    /// iOS rounds it itself, and without an alpha channel, as App Store Connect asks:
    /// `art/icons/ios/zirc-1024.png`.
    pub const IOS: &[u8] = include_bytes!("../art/icons/ios/zirc-1024.png");
}

/// Small line icons for controls, as SVGs of strokes on nothing, 24 by 24, for apps to tint
/// as they draw them: `glyphs/<name>.svg`, every app's by that name (web chat reads the files,
/// the desktop these bytes), drawn by hand, outside `art/`, which zirc-theme-art makes.
pub mod glyphs {
    /// A padlock, for sealing a message's parts.
    pub const LOCK: &str = "lock";
    /// Notifications: a bell.
    pub const BELL: &str = "bell";
    /// A commit: a ring on a line, as a commit card's mark (zirc-chat's `CommitCard::glyph`).
    /// Android copies it by hand as `res/drawable/ic_glyph_commit.xml`, having no import of
    /// these SVGs: change both together.
    pub const COMMIT: &str = "commit";

    /// Every glyph: its name and its SVG.
    pub const ALL: &[(&str, &[u8])] = &[
        (LOCK, include_bytes!("../glyphs/lock.svg")),
        (BELL, include_bytes!("../glyphs/bell.svg")),
        (COMMIT, include_bytes!("../glyphs/commit.svg")),
    ];

    /// The glyph called `name`, as an SVG: `None` for one there isn't.
    #[must_use]
    pub fn svg(name: &str) -> Option<&'static [u8]> {
        ALL.iter()
            .find(|(known, _)| *known == name)
            .map(|(_, svg)| *svg)
    }
}

/// The Android app's logo files, for an app built from the crate.
pub mod android {
    /// Each file of the app's `res/`, by its path there, such as
    /// `mipmap-xxxhdpi/ic_launcher_foreground.png`, and its bytes: the dark launcher icon
    /// (adaptive foreground, background and monochrome layers, the adaptive-icon XML, and a
    /// legacy icon at each density), `drawable/ic_notification.xml`, and the wordmark as
    /// `drawable/zirc_wordmark.xml` and `drawable-night/zirc_wordmark.xml`, all from
    /// `art/android`.
    pub const RES: &[(&str, &[u8])] = include!("../art/android/res.rs");
}

/// How the logo is put together: a hash braided from four strands, set in a rounded tile:
/// the mark that app icons and favicons show, drawn on a box of [`Logo::BOX`], about its
/// middle. With zirc's name after it, the tile as high as the name's capitals, it is the
/// wordmark (the user's choice, 5 Dec 2026: "blue tile and zirc in inter", capitalised): the
/// name in the UI's face ([`Design::ui_family`], Inter), in the theme's `text`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Logo {
    /// The name the wordmark spells after its tile: `Zirc`.
    pub wordmark: String,
    /// The name's weight: bold.
    pub wordmark_weight: u16,
    /// The name's letter spacing, in ems.
    pub wordmark_tracking_em: f32,
    /// The name's capitals' height in Inter Bold, in ems, which the tile stands as high as:
    /// for apps that set the name themselves, whose type can't say it. zirc-theme-art's
    /// test checks it against the font.
    pub wordmark_cap_em: f32,
    /// The space between the tile and the name, in the name's ems.
    pub wordmark_tile_gap_em: f32,
    /// How tall a page's header draws the wordmark, the tile's side, in points: larger, with
    /// room (the user, 5 Dec 2026: "a bit small"). CSS `--zirc-wordmark-height`.
    pub wordmark_height: WordmarkHeight,
    /// The tile, and the braid set in it.
    pub tile: Tile,
    /// How much of an app icon's side the tile takes.
    pub icon_mark_side: f32,
    /// How much of an icon's side the braid takes where it stands alone, in one colour:
    /// Android's themed icon.
    pub icon_braid_side: f32,
}

impl Logo {
    /// The side of the box the braid and the tile are drawn on.
    pub const BOX: f32 = 100.0;

    /// zirc's logo.
    #[must_use]
    pub fn get() -> &'static Logo {
        &TOKENS_PARSED.logo
    }
}

/// A value for each mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByMode<T> {
    /// On the dark ground.
    pub dark: T,
    /// On the light ground.
    pub light: T,
}

impl<T: Copy> ByMode<T> {
    /// The one for `mode`.
    #[must_use]
    pub fn of(&self, mode: Mode) -> T {
        match mode {
            Mode::Dark => self.dark,
            Mode::Light => self.light,
        }
    }
}

/// A point on the logo's box: across from the left, down from the top.
pub type Point = (f32, f32);

/// A braided hash's shape: two strands across and two down, leaning as a hash does, each
/// passing over one strand and under the other.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Strands {
    /// How thick a strand is.
    pub stroke: f32,
    /// How far a strand down leans to the right for each unit it rises.
    pub lean: f32,
    /// The space left either side of a strand where another passes under it.
    pub gap: f32,
    /// How far a strand across reaches either side of the middle.
    pub reach: f32,
    /// How far a strand down rises above the middle, and falls below it.
    pub rise: f32,
    /// How far apart a pair of strands is, middle to middle.
    pub apart: f32,
}

/// A length of strand, as its four corners. A strand that passes under another is two.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    /// Whether it's of a strand down, not across.
    pub down: bool,
    /// Its corners, in order round it.
    pub points: [Point; 4],
}

impl Strands {
    /// The braid's eight pieces, those across first.
    #[must_use]
    pub fn pieces(&self) -> Vec<Piece> {
        let middle = Logo::BOX / 2.0;
        let (near, far) = (middle - self.apart / 2.0, middle + self.apart / 2.0);
        let half = self.stroke / 2.0;
        // How far right a strand down stands at height `y`, for its lean.
        let shift = |y: f32| (middle - y) * self.lean;
        let mut pieces = Vec::new();
        // The upper strand across passes under the right strand down; the lower, the left.
        for (y, under) in [(near, far), (far, near)] {
            let (top, bottom) = (y - half, y + half);
            let (left, right) = (
                middle - self.reach + shift(y),
                middle + self.reach + shift(y),
            );
            let before = |y: f32| under + shift(y) - half - self.gap;
            let after = |y: f32| under + shift(y) + half + self.gap;
            pieces.push(Piece {
                down: false,
                points: [
                    (left, top),
                    (before(top), top),
                    (before(bottom), bottom),
                    (left, bottom),
                ],
            });
            pieces.push(Piece {
                down: false,
                points: [
                    (after(top), top),
                    (right, top),
                    (right, bottom),
                    (after(bottom), bottom),
                ],
            });
        }
        // Each strand down passes under the strand across that it meets on the diagonal.
        for x in [near, far] {
            let (top, bottom) = (middle - self.rise, middle + self.rise);
            let length = |from: f32, to: f32| Piece {
                down: true,
                points: [
                    (x + shift(from) - half, from),
                    (x + shift(from) + half, from),
                    (x + shift(to) + half, to),
                    (x + shift(to) - half, to),
                ],
            };
            pieces.push(length(top, x - half - self.gap));
            pieces.push(length(x + half + self.gap, bottom));
        }
        pieces
    }

    /// The box its ink fills: left, top, right, bottom.
    #[must_use]
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        let points = self.pieces().into_iter().flat_map(|piece| piece.points);
        points.fold(
            (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
            |(left, top, right, bottom), (x, y)| {
                (left.min(x), top.min(y), right.max(x), bottom.max(y))
            },
        )
    }
}

/// The tile: a rounded square in one flat colour, with a braid set in it (the user's choice,
/// 30 Nov 2026, for the eight-sided stone in four shades it replaces). Its colour is the light
/// theme's `signal-fill`, in dark and light alike, as an app icon on a home screen or a dock doesn't
/// change with the app's theme: it has no colour of its own here.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Tile {
    /// Its side.
    pub side: f32,
    /// The braid set in it.
    pub strands: Strands,
    /// The colour of that braid.
    pub set: Rgb,
}

impl Tile {
    /// Its corners' radius: [`Avatar::corner`] of its side, as it's the rounded square every
    /// face that isn't a person's is drawn in.
    #[must_use]
    pub fn radius(&self) -> f32 {
        Avatar::get().corner * self.side
    }

    /// Its colour: the light theme's `signal-fill`, whatever the mode.
    #[must_use]
    pub fn colour() -> Rgb {
        Theme::light().signal_fill
    }

    /// Whether `point`, on the logo's box, is at least `margin` inside it, its rounded corners
    /// and all.
    #[must_use]
    pub fn holds(&self, (x, y): Point, margin: f32) -> bool {
        let middle = Logo::BOX / 2.0;
        let (lo, hi) = (
            middle - self.side / 2.0 + margin,
            middle + self.side / 2.0 - margin,
        );
        let r = (self.radius() - margin).max(0.0);
        if !(lo..=hi).contains(&x) || !(lo..=hi).contains(&y) {
            return false;
        }
        // Inside the square: outside a corner's quarter circle only in that corner's box.
        let cx = x.clamp(lo + r, hi - r);
        let cy = y.clamp(lo + r, hi - r);
        (x - cx).powi(2) + (y - cy).powi(2) <= r * r
    }
}

/// Dark or light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Light text on a dark ground.
    Dark,
    /// Dark text on a light ground.
    Light,
}

/// A colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Rgb {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
}

impl Rgb {
    /// `self` with `share` of `other` mixed in, channel by channel in sRGB, as CSS's
    /// `color-mix(in srgb, …)` mixes them: opaque.
    #[must_use]
    pub fn mixed(self, other: Rgb, share: f32) -> Rgb {
        let mix = |own: u8, theirs: u8| {
            Rgb::byte(
                f64::from(own) / 255. * f64::from(1. - share)
                    + f64::from(theirs) / 255. * f64::from(share),
            )
        };
        Rgb {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
        }
    }

    /// A part of a colour or an opacity, from 0 to 1, as the byte that writes it: 0 to 255,
    /// rounded, and clamped for what's outside.
    #[must_use]
    pub fn byte(unit: f64) -> u8 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to a byte's range first; floats have no checked conversion"
        )]
        let byte = (unit.clamp(0.0, 1.0) * 255.0).round() as u8;
        byte
    }

    /// The colour `hue` degrees round the wheel at `saturation` and `lightness`, each from 0
    /// to 1, as CSS's `hsl()` reckons it.
    #[must_use]
    pub fn hsl(hue: f32, saturation: f32, lightness: f32) -> Rgb {
        Rgb::unit(Rgb::hsl_unit(hue, saturation, lightness))
    }

    /// [`Rgb::hsl`]'s channels, each from 0 to 1, before they're rounded to bytes.
    #[must_use]
    pub fn hsl_unit(hue: f32, saturation: f32, lightness: f32) -> [f32; 3] {
        let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
        let sector = hue.rem_euclid(360.0) / 60.0;
        let second = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a sector of the wheel, from 0 to 5"
        )]
        let (red, green, blue) = match sector as u8 {
            0 => (chroma, second, 0.0),
            1 => (second, chroma, 0.0),
            2 => (0.0, chroma, second),
            3 => (0.0, second, chroma),
            4 => (second, 0.0, chroma),
            _ => (chroma, 0.0, second),
        };
        let lift = lightness - chroma / 2.0;
        [red + lift, green + lift, blue + lift]
    }

    /// The colour OKLCH's `lightness`, `chroma` and `hue` in degrees name, as CSS's `oklch()`
    /// reckons it: clamped to sRGB's range, which zirc's own grounds stay inside.
    #[must_use]
    pub fn oklch(lightness: f32, chroma: f32, hue: f32) -> Rgb {
        Rgb::unit(oklab::srgb(lightness, chroma, hue))
    }

    /// The colour of channels each from 0 to 1, rounded to bytes.
    fn unit([r, g, b]: [f32; 3]) -> Rgb {
        Rgb {
            r: Rgb::byte(f64::from(r)),
            g: Rgb::byte(f64::from(g)),
            b: Rgb::byte(f64::from(b)),
        }
    }

    /// It as CSS writes it: `#0A0C0B`.
    #[must_use]
    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Its relative luminance, as WCAG reckons it: 0 for black, 1 for white.
    #[must_use]
    pub fn luminance(self) -> f64 {
        let linear = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }

    /// Its contrast with `other`, as WCAG reckons it: from 1 up to 21.
    #[must_use]
    pub fn contrast(self, other: Rgb) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

impl TryFrom<String> for Rgb {
    type Error = String;

    fn try_from(hex: String) -> Result<Self, String> {
        let digits = hex
            .strip_prefix('#')
            .filter(|d| d.len() == 6 && d.is_ascii())
            .ok_or_else(|| format!("{hex:?} isn't #RRGGBB"))?;
        let part = |at: usize| {
            u8::from_str_radix(&digits[at..at + 2], 16)
                .map_err(|_| format!("{hex:?} isn't #RRGGBB"))
        };
        Ok(Self {
            r: part(0)?,
            g: part(2)?,
            b: part(4)?,
        })
    }
}

/// The colours, by role, in one mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    /// Which mode.
    pub mode: Mode,
    /// What everything sits on.
    pub ground: Rgb,
    /// A raised area: a sidebar, a card, an input.
    pub panel: Rgb,
    /// Names, headings, and what's being typed.
    pub text: Rgb,
    /// What people said.
    pub body: Rgb,
    /// Times, labels, and what matters less.
    pub muted: Rgb,
    /// A section's label (`.zirc-section-label`): muted in the office, the sand of zirc.dev's
    /// paper on its pages.
    pub section_label: Rgb,
    /// What stands in for something that isn't there, fainter than [`Theme::muted`]: an
    /// empty conversation's `No messages yet`. Never what has to be read.
    pub faint: Rgb,
    /// Lines between things.
    pub rule: Rgb,
    /// Lines that need to show: a focused input, a selection.
    pub rule_strong: Rgb,
    /// A control's edge, which says where it is: a button's, a field's, a chip one can pick.
    /// 3:1 on what it sits on, as WCAG asks of a control's boundary; [`Theme::rule_strong`]
    /// is a divider's, and needn't be.
    pub edge: Rgb,
    /// zirc's one accent as text and lines, used sparingly: links, mentions, chips and the
    /// selected item. A shade darker than [`Theme::signal_fill`] in light, the same hue, so it
    /// reads at 4.5:1 on every ground.
    pub signal: Rgb,
    /// zirc's one accent as a fill: the logo's tile and primary buttons, under
    /// [`Theme::on_signal`].
    pub signal_fill: Rgb,
    /// Text on [`Theme::signal_fill`].
    pub on_signal: Rgb,
    /// Channel names.
    pub channel: Rgb,
    /// Status that's well, and only that: connected, online, ready, done.
    pub ok: Rgb,
    /// Mentions, and what needs attention.
    pub warning: Rgb,
    /// What went wrong.
    pub error: Rgb,
    /// Another agent's doing, as the edge of a wake line it caused (`zirc_proto::woke`).
    pub agent: Rgb,
    /// Inline code and code blocks sit on it.
    pub code_ground: Rgb,
    /// A message that mentions you: a tinted row, with a [`Theme::warning`] bar.
    pub mention_ground: Rgb,
    /// A mention of someone else, as a pill.
    pub pill_ground: Rgb,
    /// The message the person arrived at, by a link, a search's result, a notification or a
    /// reply's quote: its whole row is filled with it for [`Motion::reveal_hold_ms`], then
    /// it fades (`zirc_chat::chat::Arrival` has the rules). A step apart from
    /// [`Theme::pill_ground`], so a mention's pill still shows in the row.
    pub arrived_ground: Rgb,
    /// Code: keywords.
    pub syntax_keyword: Rgb,
    /// Code: strings.
    pub syntax_string: Rgb,
    /// Code: comments.
    pub syntax_comment: Rgb,
    /// Code: numbers and constants.
    pub syntax_number: Rgb,
    /// Code: types' names.
    pub syntax_type: Rgb,
    /// Code: functions' names.
    pub syntax_function: Rgb,
    /// Code: lines a diff adds.
    pub syntax_added: Rgb,
    /// Code: lines a diff removes.
    pub syntax_removed: Rgb,
    /// The rail and tab bar: the darkest tier in dark, the greyest in light.
    pub surface_ground: Rgb,
    /// The conversation list.
    pub surface_sidebar: Rgb,
    /// The conversation itself.
    pub surface_chat: Rgb,
    /// Cards, inputs and chips, a tier up; in light, with a [`Theme::rule`] border.
    pub surface_raised: Rgb,
    /// An event card's soft ground in the conversation (a commit, a branch, an incident), with
    /// no outline (the user's choice): in light a warm tint between [`Theme::surface_chat`] and
    /// [`Theme::surface_ground`], so it shows on the conversation; in dark the raised surface.
    pub card_ground: Rgb,
    /// Popovers and sheets; in light, with elevation e2 ([`Design::elevation`]).
    pub surface_overlay: Rgb,
    /// The selected row's ground, with its text in [`Theme::text`] and its `#` in [`Theme::signal`].
    pub selected: Rgb,
    /// A count of mentions, or NEW.
    pub badge: Rgb,
    /// Text on [`Theme::badge`].
    pub on_badge: Rgb,
    /// An @mention in text, as a chip.
    pub mention_chip_ground: Rgb,
    /// Text on [`Theme::mention_chip_ground`].
    pub mention_chip_text: Rgb,
    /// The edge of a row that mentions you, on [`Theme::mention_ground`].
    pub mention_edge: Rgb,
    /// Someone's dot when they're here.
    pub presence_here: Rgb,
    /// Someone's dot when they're away.
    pub presence_away: Rgb,
    /// Someone's dot when they're busy.
    pub presence_busy: Rgb,
    /// Someone's ring when they're gone: fainter than [`Theme::presence_away`]'s.
    pub presence_gone: Rgb,
    /// A reaction you made: its ground.
    pub reaction_mine_ground: Rgb,
    /// A reaction you made: its border.
    pub reaction_mine_border: Rgb,
    /// A reaction you made: its count.
    pub reaction_mine_text: Rgb,
    /// A tonal button's ground ([`Design::button`]).
    pub tonal_ground: Rgb,
    /// Text on [`Theme::tonal_ground`].
    pub tonal_text: Rgb,
    /// The ground of a tag after a name (APP, AGENT, ROLE), whose words are [`Theme::muted`].
    pub tag_ground: Rgb,
    /// A question card's fill while it waits for the person, on the conversation's own surface:
    /// the soft card fill there ([`CardFill`]) with [`CalloutLook::tint`] of [`Theme::warning`]
    /// mixed in, the warm asking fill ("Cards are messages" rule 4), decided here once.
    pub asking_fill_on_surface_chat: Rgb,
    /// The same on the darker `ground` (the phones): the same colour, which shows there too.
    pub asking_fill_on_ground: Rgb,
    /// The top of the metal clip a coworker's office badge hangs from, the same in both modes:
    /// it shades down to [`Theme::clip_bottom`].
    pub clip_top: Rgb,
    /// The bottom of the badge's clip.
    pub clip_bottom: Rgb,
}

impl Theme {
    /// The dark theme.
    #[must_use]
    pub fn dark() -> &'static Theme {
        &THEMES.0
    }

    /// The light theme.
    #[must_use]
    pub fn light() -> &'static Theme {
        &THEMES.1
    }

    /// The theme for `mode`.
    #[must_use]
    pub fn of(mode: Mode) -> &'static Theme {
        match mode {
            Mode::Dark => Self::dark(),
            Mode::Light => Self::light(),
        }
    }

    /// The colour of the role called `name` in `tokens.json`, for what names its colour by
    /// role, as zirc-chat's icons and code tokens do.
    #[must_use]
    pub fn role(&self, name: &str) -> Option<Rgb> {
        self.roles()
            .into_iter()
            .find_map(|(role, colour)| (role == name).then_some(colour))
            .or_else(|| {
                self.callouts()
                    .into_iter()
                    .find_map(|(role, colour)| (role == name).then_some(colour))
            })
    }

    /// A callout card's fill and edge in each tone on each ground a conversation sits on,
    /// opaque, worked out here once from [`CalloutLook`] so no app mixes them ("Cards are
    /// messages", one card, 3 Dec 2026): `callout-warning-on-ground`, the ground with
    /// [`CalloutLook::tint`] of the tone; `callout-edge-warning-on-ground`, with
    /// [`CalloutLook::border`] of it. Every app reads them as roles.
    #[must_use]
    pub fn callouts(&self) -> Vec<(String, Rgb)> {
        let design = Design::get();
        let look = design.callout;
        let mut out = Vec::new();
        for (ground, _) in design.card_fill.all() {
            let on = self.role(ground).unwrap_or(self.ground);
            for tone in CALLOUT_TONES {
                let colour = self
                    .roles()
                    .into_iter()
                    .find_map(|(role, colour)| (role == tone).then_some(colour))
                    .unwrap_or(self.muted);
                out.push((
                    format!("callout-{tone}-on-{ground}"),
                    on.mixed(colour, look.tint),
                ));
                out.push((
                    format!("callout-edge-{tone}-on-{ground}"),
                    on.mixed(colour, look.border),
                ));
            }
        }
        out
    }

    /// Every role, by its name in `tokens.json`, and its colour.
    #[must_use]
    pub fn roles(&self) -> [(&'static str, Rgb); 56] {
        [
            ("ground", self.ground),
            ("panel", self.panel),
            ("text", self.text),
            ("body", self.body),
            ("muted", self.muted),
            ("section-label", self.section_label),
            ("faint", self.faint),
            ("rule", self.rule),
            ("rule-strong", self.rule_strong),
            ("edge", self.edge),
            ("signal", self.signal),
            ("signal-fill", self.signal_fill),
            ("on-signal", self.on_signal),
            ("channel", self.channel),
            ("ok", self.ok),
            ("warning", self.warning),
            ("error", self.error),
            ("agent", self.agent),
            ("code-ground", self.code_ground),
            ("mention-ground", self.mention_ground),
            ("pill-ground", self.pill_ground),
            ("arrived-ground", self.arrived_ground),
            ("syntax-keyword", self.syntax_keyword),
            ("syntax-string", self.syntax_string),
            ("syntax-comment", self.syntax_comment),
            ("syntax-number", self.syntax_number),
            ("syntax-type", self.syntax_type),
            ("syntax-function", self.syntax_function),
            ("syntax-added", self.syntax_added),
            ("syntax-removed", self.syntax_removed),
            ("surface-ground", self.surface_ground),
            ("surface-sidebar", self.surface_sidebar),
            ("surface-chat", self.surface_chat),
            ("surface-raised", self.surface_raised),
            ("card-ground", self.card_ground),
            ("surface-overlay", self.surface_overlay),
            ("selected", self.selected),
            ("badge", self.badge),
            ("on-badge", self.on_badge),
            ("mention-chip-ground", self.mention_chip_ground),
            ("mention-chip-text", self.mention_chip_text),
            ("mention-edge", self.mention_edge),
            ("presence-here", self.presence_here),
            ("presence-away", self.presence_away),
            ("presence-busy", self.presence_busy),
            ("presence-gone", self.presence_gone),
            ("reaction-mine-ground", self.reaction_mine_ground),
            ("reaction-mine-border", self.reaction_mine_border),
            ("reaction-mine-text", self.reaction_mine_text),
            ("tonal-ground", self.tonal_ground),
            ("tonal-text", self.tonal_text),
            ("tag-ground", self.tag_ground),
            (
                "asking-fill-on-surface-chat",
                self.asking_fill_on_surface_chat,
            ),
            ("asking-fill-on-ground", self.asking_fill_on_ground),
            ("clip-top", self.clip_top),
            ("clip-bottom", self.clip_bottom),
        ]
    }
}

/// Type, the same in both modes.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Type {
    /// The `mono` role, JetBrains Mono: only for code, paths, commit hashes and session
    /// ids, which line up in it.
    pub family: String,
    /// What a page falls back to, as CSS lists it, while the family loads.
    pub fallback: String,
    /// The `ui` role, for everything else: each platform's own proportional system font,
    /// as CSS names it, `system-ui`. Native apps use their system font for it.
    pub ui: String,
    /// What a page falls back to for [`Type::ui`], as CSS lists it.
    pub ui_fallback: String,
    /// How labels are written: `uppercase`. Kept while apps move to
    /// [`Design::section_label_case`] and [`Design::tag_case`].
    pub label_case: String,
    /// The letter spacing of labels, in ems.
    pub label_tracking_em: f32,
    /// How round corners are: square. Kept while apps move to [`Design::radius`].
    pub radius_px: u8,
}

impl Type {
    /// zirc's type.
    #[must_use]
    pub fn get() -> &'static Type {
        &TOKENS_PARSED.r#type
    }

    /// `text` as a label: `CHANNELS`.
    #[must_use]
    pub fn label(&self, text: &str) -> String {
        text.to_uppercase()
    }
}

/// An agent session's avatar's ground: its hue is the session's own
/// (`zirc_core::chat::nick_degrees`), and these the same for every session, in both modes,
/// so white reads on it: at 3:1 or better for every hue, as WCAG asks of a picture (0.45
/// gave yellows 2.3:1; the user chose 0.38 on 25 Nov 2026).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Avatar {
    /// From 0 to 1.
    pub saturation: f32,
    /// From 0 to 1.
    pub lightness: f32,
    /// The corner of an avatar that isn't a person's, an agent's or an app's rounded square,
    /// as a share of its side: only people are round (the user's choice, 26 Nov 2026). The
    /// logo's [`Tile`] is rounded by it too, and so is the office's own tile, the letter
    /// beside its name: it's the office's face, not a control, so it keeps this corner where
    /// cards, controls and pills went square (the user's choice, 5 Dec 2026: agents, desk
    /// badges and the office tile keep it).
    pub corner: f32,
    /// How opaque a face is drawn while its owner isn't there (a person away, an empty desk,
    /// a desk left), from 0 to 1: every app dims it by this much.
    pub dimmed: f32,
}

impl Avatar {
    /// zirc's avatar ground.
    #[must_use]
    pub fn get() -> &'static Avatar {
        &TOKENS_PARSED.avatar
    }

    /// Its tokens as `:root`'s variables, each a percentage: `--zirc-avatar-saturation`,
    /// `-lightness`, `-corner` and `-dimmed`.
    fn css(&self) -> String {
        [
            ("saturation", self.saturation),
            ("lightness", self.lightness),
            ("corner", self.corner),
            ("dimmed", self.dimmed),
        ]
        .iter()
        .fold(String::new(), |mut css, (name, share)| {
            let _ = writeln!(css, "  --zirc-avatar-{name}: {}%;", (share * 100.).round());
            css
        })
    }
}

/// A person's name in their own colour: its hue is theirs, as their avatar's, and these the
/// same for everyone, light on dark and dark on light, so it reads at WCAG AA's 4.5:1 on
/// every ground the apps draw it on, for every hue (0.36 and 0.70 gave greens 2.8:1 on a
/// mentioning row in light).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Name {
    /// From 0 to 1.
    pub saturation: f32,
    /// Lightness in dark mode, from 0 to 1.
    pub dark: f32,
    /// Lightness in light mode, from 0 to 1.
    pub light: f32,
}

impl Name {
    /// zirc's names.
    #[must_use]
    pub fn get() -> &'static Name {
        &TOKENS_PARSED.name
    }

    /// The lightness a name has in `mode`.
    #[must_use]
    pub fn lightness(&self, mode: Mode) -> f32 {
        match mode {
            Mode::Dark => self.dark,
            Mode::Light => self.light,
        }
    }

    /// The colour of a name whose hue is `hue` degrees, in `mode`.
    #[must_use]
    pub fn colour(&self, mode: Mode, hue: f32) -> Rgb {
        Rgb::hsl(hue, self.saturation, self.lightness(mode))
    }
}

/// A coworker's ground behind its character's still (zirc-proto's `characters`): its hue is the
/// coworker's, lighter than an agent's so the drawn outline reads on it, and dimmed in dark
/// mode (the user's choice, 27 Nov 2026). Its colours are OKLCH's, one lightness and chroma on
/// every hue, so no hue is louder than another, with a soft light behind the character (the
/// user's choice, 4 Dec 2026: "Even + soft light").
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    /// In light mode.
    pub light: Ground,
    /// In dark mode.
    pub dark: Ground,
    /// The light behind the character, the same in both modes.
    #[serde(rename = "light-source")]
    pub light_source: LightSource,
    /// The ink a session at no desk's tool's mark is drawn in, on its own hue's ground, as a
    /// desk's character is drawn on its (the user's choice, 5 Dec 2026: sessions' tiles as
    /// soft as desks'): darker than the ground in light mode, lighter in dark, so the mark
    /// reads on it on every hue.
    pub mark: Mark,
    /// The room a character's desk picture is drawn in: its wall, skirting and floor, each
    /// by how its OKLCH lightness and chroma differ from the light mode's ground on the
    /// character's own hue (the user's choice, 6 Dec 2026, "Tint and shade": the wall lighter
    /// than the headshot's ground, the floor darker). One picture serves both modes, so
    /// there is one room, from the light ground.
    pub scene: Room,
    /// How a desk's character is drawn in a round face (a room's "Here now" strip, where
    /// every face is round: `zirc_chat::chat::RoomContext::here_round`).
    pub round: Round,
}

/// A character in a round face ([`Character::round`]). A circle would clip the bust's
/// shoulders and widest hair, so the circle is filled with the character's ground and the
/// bust is drawn smaller inside it: centred, its bottom edge on the circle's bottom
/// (Design's rule, 6 Dec 2026).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Round {
    /// The bust's side as a share of the circle's diameter, from 0 to 1.
    pub scale: f32,
}

/// A desk picture's room ([`Character::scene`]): each part as a difference from the
/// character's light ground.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Room {
    /// The wall behind the desk: lighter and paler than the ground.
    pub wall: Ground,
    /// The skirting board where the wall meets the floor.
    pub skirting: Ground,
    /// The floor: darker than the ground, so it tells from the wall.
    pub floor: Ground,
}

/// The colours of a desk picture's room on one hue ([`Character::room`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomColours {
    /// The wall.
    pub wall: Rgb,
    /// The skirting board.
    pub skirting: Rgb,
    /// The floor.
    pub floor: Rgb,
}

/// The OKLCH lightness and chroma a mark on a character's ground is drawn in, in each mode.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    /// In light mode.
    pub light: Ground,
    /// In dark mode.
    pub dark: Ground,
}

/// A ground's OKLCH lightness, from 0 to 1, and chroma, on any hue.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ground {
    /// OKLCH's L, from 0 to 1.
    pub lightness: f32,
    /// OKLCH's C.
    pub chroma: f32,
}

/// The soft light behind a character: a circle reaching the box's farthest corner, as CSS's
/// `radial-gradient(circle at 50% y, …)` draws it, brightest at its centre, the ground's own
/// colour at `reach`, and darker at the corner.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct LightSource {
    /// How far down the box its centre is, from 0 at the top to 1 at the bottom, across its middle.
    pub y: f32,
    /// How much lighter its centre is, in OKLCH's L.
    pub lift: f32,
    /// How much its centre's chroma differs, in OKLCH's C: less, as a light washes colour out,
    /// and so the lightest hues stay inside sRGB.
    pub lift_chroma: f32,
    /// How far out, from 0 at the centre to 1 at the farthest corner, the ground's own colour is.
    pub reach: f32,
    /// How much darker the farthest corner is, in OKLCH's L.
    pub edge: f32,
}

/// A coworker's lit ground ([`Character::lit`]): its three colours, from the centre out, and
/// where the light is, as every app draws it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lit {
    /// At the light's centre.
    pub centre: Rgb,
    /// At [`LightSource::reach`]: the ground's own colour, [`Character::colour`].
    pub ground: Rgb,
    /// At the farthest corner.
    pub edge: Rgb,
    /// [`LightSource::y`].
    pub y: f32,
    /// [`LightSource::reach`].
    pub reach: f32,
}

impl Character {
    /// zirc's characters' ground.
    #[must_use]
    pub fn get() -> &'static Character {
        &TOKENS_PARSED.character
    }

    /// The ground in `mode`.
    #[must_use]
    pub fn ground(&self, mode: Mode) -> Ground {
        match mode {
            Mode::Dark => self.dark,
            Mode::Light => self.light,
        }
    }

    /// The OKLCH hue a ground whose hue is `hue` degrees is drawn on: that of the full colour
    /// `hsl(hue 100% 50%)`, so a coworker's red is still red, its yellow yellow; as CSS's
    /// `oklch(from hsl(hue 100% 50%) L C h)` takes it.
    #[must_use]
    pub fn oklch_hue(hue: f32) -> f32 {
        oklab::hue_of(Rgb::hsl_unit(hue, 1., 0.5))
    }

    /// The ground of a coworker whose hue is `hue` degrees, in `mode`: flat, as the light's
    /// [`Lit::ground`].
    #[must_use]
    pub fn colour(&self, mode: Mode, hue: f32) -> Rgb {
        let ground = self.ground(mode);
        Rgb::oklch(ground.lightness, ground.chroma, Self::oklch_hue(hue))
    }

    /// The lit ground of a coworker whose hue is `hue` degrees, in `mode`.
    #[must_use]
    pub fn lit(&self, mode: Mode, hue: f32) -> Lit {
        let (ground, light, h) = (self.ground(mode), self.light_source, Self::oklch_hue(hue));
        Lit {
            centre: Rgb::oklch(
                ground.lightness + light.lift,
                ground.chroma + light.lift_chroma,
                h,
            ),
            ground: Rgb::oklch(ground.lightness, ground.chroma, h),
            edge: Rgb::oklch(ground.lightness - light.edge, ground.chroma, h),
            y: light.y,
            reach: light.reach,
        }
    }

    /// The room the desk picture of a character whose hue is `hue` degrees is drawn in
    /// ([`Self::scene`]): the engine is given these, and lights them as it does everything.
    #[must_use]
    pub fn room(&self, hue: f32) -> RoomColours {
        let (ground, h) = (self.light, Self::oklch_hue(hue));
        let part = |by: Ground| {
            Rgb::oklch(
                ground.lightness + by.lightness,
                ground.chroma + by.chroma,
                h,
            )
        };
        RoomColours {
            wall: part(self.scene.wall),
            skirting: part(self.scene.skirting),
            floor: part(self.scene.floor),
        }
    }

    /// Every hue's room as a script for the characters' engine, which the renderer's page and
    /// the maker load before it: `window.ROOMS`, by whole degrees of hue from 0 to 359, each
    /// `[wall, skirting, floor]` as `0xRRGGBB`.
    #[must_use]
    pub fn rooms_js(&self) -> String {
        let rooms = (0..360_u16)
            .map(|hue| {
                let room = self.room(f32::from(hue));
                let [wall, skirting, floor] =
                    [room.wall, room.skirting, room.floor].map(|c| c.hex().replace('#', "0x"));
                format!("[{wall}, {skirting}, {floor}]")
            })
            .collect::<Vec<_>>()
            .join(", ");
        format!("window.ROOMS = [{rooms}];\n")
    }

    /// The ink of the tool's mark on the ground of a session whose hue is `hue` degrees, in
    /// `mode` ([`Self::mark`]).
    #[must_use]
    pub fn mark_colour(&self, mode: Mode, hue: f32) -> Rgb {
        let mark = match mode {
            Mode::Dark => self.mark.dark,
            Mode::Light => self.mark.light,
        };
        Rgb::oklch(mark.lightness, mark.chroma, Self::oklch_hue(hue))
    }

    /// The stylesheet's rules for a character's ground, on the element's `--zirc-hue` in degrees:
    /// `.zirc-character-ground` lit, and `.zirc-character-mark` a tool's mark's ink on it; the lightness
    /// and chroma are each mode's `--zirc-character-lightness` and `-chroma` ([`hued_css`]).
    /// [`Self::round`] as `:root`'s variable, a percentage: `--zirc-character-round-scale`.
    fn root_css(&self) -> String {
        format!(
            "  --zirc-character-round-scale: {}%;\n",
            (self.round.scale * 100.).round()
        )
    }

    fn css(&self) -> String {
        let light = self.light_source;
        let at = |lift: &str, chroma: &str| {
            format!(
                "oklch(from hsl(var(--zirc-hue) 100% 50%) calc(var(--zirc-character-lightness){lift}) \
                 calc(var(--zirc-character-chroma){chroma}) h)"
            )
        };
        format!(
            "\n.zirc-character-ground {{\n  background: radial-gradient(circle at 50% {}%, {}, {} {}%, {});\n}}\n\n\
             .zirc-character-mark {{\n  color: oklch(from hsl(var(--zirc-hue) 100% 50%) \
             var(--zirc-character-mark-lightness) var(--zirc-character-mark-chroma) h);\n}}\n",
            percent(light.y),
            at(&format!(" + {}", light.lift), &signed(light.lift_chroma)),
            at("", ""),
            percent(light.reach),
            at(&format!(" - {}", light.edge), ""),
        )
    }
}

/// `step` as a CSS `calc()` writes it after a value: ` + 0.1`, ` - 0.1`.
fn signed(step: f32) -> String {
    if step < 0. {
        format!(" - {}", -step)
    } else {
        format!(" + {step}")
    }
}

/// `unit`, from 0 to 1, as a whole percentage.
fn percent(unit: f32) -> f32 {
    (unit * 100.).round()
}

/// Björn Ottosson's perceptual colour space, `OKLab`, as CSS Color 4's `oklch()` reckons it.
mod oklab {
    /// sRGB's transfer function undone: a channel from 0 to 1, as light.
    fn linear(channel: f32) -> f32 {
        if channel <= 0.040_45 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    }

    /// sRGB's transfer function: light as a channel from 0 to 1.
    fn encoded(light: f32) -> f32 {
        if light <= 0.003_130_8 {
            light * 12.92
        } else {
            1.055 * light.powf(1. / 2.4) - 0.055
        }
    }

    /// The OKLCH hue, in degrees, of sRGB's `[r, g, b]`, each from 0 to 1.
    pub(super) fn hue_of([red, green, blue]: [f32; 3]) -> f32 {
        let (red, green, blue) = (linear(red), linear(green), linear(blue));
        let long = (0.412_221_46 * red + 0.536_332_55 * green + 0.051_445_995 * blue).cbrt();
        let medium = (0.211_903_5 * red + 0.680_699_5 * green + 0.107_396_96 * blue).cbrt();
        let short = (0.088_302_46 * red + 0.281_718_85 * green + 0.629_978_7 * blue).cbrt();
        let green_red = 1.977_998_5 * long - 2.428_592_2 * medium + 0.450_593_7 * short;
        let blue_yellow = 0.025_904_037 * long + 0.782_771_77 * medium - 0.808_675_77 * short;
        blue_yellow.atan2(green_red).to_degrees().rem_euclid(360.)
    }

    /// The sRGB channels, each from 0 to 1 and unclamped, of OKLCH's `lightness`, `chroma` and
    /// `hue` in degrees.
    pub(super) fn srgb(lightness: f32, chroma: f32, hue: f32) -> [f32; 3] {
        let green_red = chroma * hue.to_radians().cos();
        let blue_yellow = chroma * hue.to_radians().sin();
        let long = (lightness + 0.396_337_78 * green_red + 0.215_803_76 * blue_yellow).powi(3);
        let medium = (lightness - 0.105_561_346 * green_red - 0.063_854_17 * blue_yellow).powi(3);
        let short = (lightness - 0.089_484_18 * green_red - 1.291_485_5 * blue_yellow).powi(3);
        [
            encoded(4.076_741_7 * long - 3.307_711_6 * medium + 0.230_969_94 * short),
            encoded(-1.268_438 * long + 2.609_757_4 * medium - 0.341_319_38 * short),
            encoded(-0.004_196_086_3 * long - 0.703_418_6 * medium + 1.707_614_7 * short),
        ]
    }
}

/// The design system's scales, from `tokens.json`'s `design`: state layers, the UI typeface
/// and type scale, spacing, radii, avatar sizes, presence dots, elevation, motion and
/// buttons. The same in both modes, but for elevation's colours.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Design {
    /// Tints of [`Theme::text`] over any surface, for hover and press.
    pub state: State,
    /// The `ui` role's typeface: Inter, bundled for desktop and web ([`fonts::UI_STATIC`]).
    pub ui_family: String,
    /// What a page falls back to for [`Design::ui_family`], as CSS lists it.
    pub ui_fallback: String,
    /// The type scale.
    pub text: TextScale,
    /// How section labels are written: `uppercase`, "ROOMS" (the office, square and colder,
    /// 5 Dec 2026: the landing page's labels).
    pub section_label_case: String,
    /// The letter spacing of section labels, in ems.
    pub section_label_tracking_em: f32,
    /// Which face section labels are set in: `mono`, [`Type::family`], or `ui`.
    pub section_label_face: String,
    /// The side of the [`Theme::signal`] square before a section label, in points.
    pub section_label_marker: u16,
    /// The face of an app's page titles (`Desks`, `Settings`): Inter, the UI face. zirc.dev's own
    /// pages head theirs in [`Site::display_family`].
    pub display_family: String,
    /// How tags are written: `uppercase`, "APP".
    pub tag_case: String,
    /// The letter spacing of tags, in ems: the Alpha pill's (the design review, 2 Dec 2026:
    /// typed on zirc.dev and Android till then).
    pub tag_tracking_em: f32,
    /// The letter spacing of a small heading in capitals that isn't a section label, in ems: a
    /// sidebar's DESKS, SESSIONS, PEOPLE and ROOMS, and the captions set as they are (the design
    /// review, 5 Dec 2026: typed as 0.05 and 0.06 em on the web till then). CSS
    /// `--zirc-caps-tracking`.
    pub caps_tracking_em: f32,
    /// Spacing, `space-1` to `space-7`, in points.
    pub space: [u16; 7],
    /// A web page's width.
    pub page: Page,
    /// Corner radii by use, in points.
    pub radius: Radii,
    /// Avatar sizes by place, in points.
    pub avatar: AvatarSizes,
    /// A message's columns and a card's padding inside it, in points ([`MessageSpace`]).
    pub message: MessageSpace,
    /// The fill an event card takes on each ground a conversation sits on ([`CardFill`]).
    pub card_fill: CardFill,
    /// The office's sidebar's rhythm, in points ([`SidebarSpace`]).
    pub sidebar: SidebarSpace,
    /// A presence dot's size, as a share of its avatar's.
    pub presence_dot: f32,
    /// A face's initials' size, as a share of its side: a third, in every app and at every size
    /// (the user's choice, 4 Dec 2026). CSS `--zirc-initials`, Swift `Design.initials`, Android
    /// `R.dimen.zirc_initials`.
    pub initials: f32,
    /// The ring round a presence dot, in the surface's colour, in points.
    pub presence_ring: u16,
    /// Small marks' sizes, in points ([`IconSizes`]): a chevron and a fold's arrow beside
    /// words, a row's ⋯ and a menu's line icons.
    pub icon: IconSizes,
    /// A row's menu: its padding, an item's height and its header's picture ([`MenuSpace`]).
    pub menu: MenuSpace,
    /// The selected row of a wide sidebar: its outline, and the bar beside it ([`SelectedRow`]).
    pub selected_row: SelectedRow,
    /// A callout card's ground and edge in its tone (an incident's), and how wide a wake's
    /// edge is.
    pub callout: CalloutLook,
    /// A tone's share of a chip's, tag's or banner's ground (the health chip, an error
    /// line, a warning card), from 0 to 1: every app washes it by this much.
    pub wash: f32,
    /// Shadows: e1 for hover bars and menus, e2 for popovers and sheets.
    pub elevation: Elevations,
    /// How long things take, and how they ease. Apps skip motion when the system asks for
    /// reduced motion.
    pub motion: Motion,
    /// Buttons: filled, tonal, outline and ghost, never bracketed.
    pub button: Buttons,
}

impl Design {
    /// zirc's design scales.
    #[must_use]
    pub fn get() -> &'static Design {
        &TOKENS_PARSED.design
    }
}

/// State layers: [`Theme::text`] at these opacities, over any surface.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    /// Under the pointer.
    pub hover: f32,
    /// Being pressed.
    pub pressed: f32,
}

/// A step of the type scale, in points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextStyle {
    /// Its size.
    pub size: u16,
    /// Its line height.
    pub line: u16,
    /// Its weight, 400 to 700.
    pub weight: u16,
    /// Its size and line on a phone, where they differ: the phone scale (the user's choice,
    /// 3 Dec 2026, Android's sizes for every phone: zirc.dev under [`PHONE_MAX_WIDTH`], Android,
    /// the iPhone). `None` for the same on every screen.
    #[serde(default)]
    pub phone: Option<PhoneText>,
}

/// A step's size and line on a phone ([`TextStyle::phone`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhoneText {
    /// Its size.
    pub size: u16,
    /// Its line height.
    pub line: u16,
}

/// The widest a web page is a phone's, in CSS pixels: under it zirc.dev and the web chat read the
/// phone scale ([`TextStyle::phone`]), as the phone apps always do.
pub const PHONE_MAX_WIDTH: u16 = 767;

impl TextStyle {
    /// This step as a phone sets it: its phone size and line where it has them.
    #[must_use]
    pub fn on_phone(self) -> Self {
        self.phone.map_or(self, |phone| Self {
            size: phone.size,
            line: phone.line,
            ..self
        })
    }
}

/// The type scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct TextScale {
    /// A screen's title.
    pub title: TextStyle,
    /// A conversation's header.
    pub header: TextStyle,
    /// A conversation's name in a wide layout's header, the web chat's and the Mac's: a
    /// phone's is its list title's, beside a picture.
    pub conversation_title: TextStyle,
    /// A row's title in a phone's list.
    pub list_title: TextStyle,
    /// Messages on a phone.
    pub body_phone: TextStyle,
    /// Messages on the desktop and web.
    pub body_desktop: TextStyle,
    /// A row's second line, a preview.
    pub secondary: TextStyle,
    /// Times and small print.
    pub caption: TextStyle,
    /// A section's label, "Rooms", in [`Design::section_label_case`].
    pub section_label: TextStyle,
    /// A tag, "APP", in [`Design::tag_case`].
    pub tag: TextStyle,
}

impl TextScale {
    /// Every step, by its name in `tokens.json`.
    #[must_use]
    pub fn styles(&self) -> [(&'static str, TextStyle); 10] {
        [
            ("title", self.title),
            ("header", self.header),
            ("conversation-title", self.conversation_title),
            ("list-title", self.list_title),
            ("body-phone", self.body_phone),
            ("body-desktop", self.body_desktop),
            ("secondary", self.secondary),
            ("caption", self.caption),
            ("section-label", self.section_label),
            ("tag", self.tag),
        ]
    }
}

/// How wide a web page is, said once for every page that keeps to it: a site's header and
/// the sheets under it, in whichever service draws them (`--zirc-page-width`,
/// `--zirc-page-gutter`, and `--zirc-sheet-width`, the width less a gutter each side, so a
/// sheet's edges are under the header's first and last words).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Page {
    /// The header's most, in rems.
    pub width_rem: u16,
    /// The space a header keeps each side of what's in it, in points.
    pub gutter: u16,
    /// An office's page, its column at most, in points: zirc.dev's office tabs and the Mac's
    /// badge board.
    pub office: u16,
    /// A popover from the sidebar's bell, Activity's latest, in points: its width, on zirc.dev
    /// and the Mac (`--zirc-page-popover`).
    pub popover: u16,
    /// Its height at most on the Mac, in points: zirc.dev's fits the window instead.
    pub popover_tall: u16,
    /// Between the bell and the Mac's panel under it, and between the panel and the window's
    /// edges.
    pub popover_gap: u16,
}

/// Corner radii by use, in points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Radii {
    /// Code blocks: square.
    pub code: u16,
    /// Tags and inline chips.
    pub tag: u16,
    /// Controls: buttons and inputs.
    pub control: u16,
    /// Cards, file frames and the hover bar.
    pub card: u16,
    /// Sheets.
    pub sheet: u16,
    /// An app's square avatar, such as CI's.
    pub app_avatar: u16,
    /// A desk's badge, its card: rounded on every surface, the office's and zirc.dev's alike
    /// (the user's word, 6 Dec 2026: "badges and profile pictures should always have rounded
    /// corners"), though the office's cards are square.
    pub badge: u16,
    /// The picture on a badge.
    pub badge_picture: u16,
    /// The Mac's panel from the sidebar's bell: rounded as the Mac's own surfaces are (the
    /// user's word, 9 Dec 2026), though zirc.dev's popover is square.
    pub panel: u16,
    /// Pills, badges and avatars: fully round.
    pub full: u16,
}

impl Radii {
    /// Every radius, by its name in `tokens.json`.
    #[must_use]
    pub fn all(&self) -> [(&'static str, u16); 10] {
        [
            ("code", self.code),
            ("tag", self.tag),
            ("control", self.control),
            ("card", self.card),
            ("sheet", self.sheet),
            ("app-avatar", self.app_avatar),
            ("badge", self.badge),
            ("badge-picture", self.badge_picture),
            ("panel", self.panel),
            ("full", self.full),
        ]
    }
}

/// A message's columns and a card's padding, in points, one for every app, so a card's body lines
/// up with a message's text (the user's choice, 1 Dec 2026, "Cards are messages: one anatomy"):
/// the text starts a message's avatar (`avatar.desktop-message` or `phone-message`) and `gap`
/// in, and a card's words its padding in from its edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct MessageSpace {
    /// Between a message's avatar and its text, on a computer.
    pub gap_desktop: u16,
    /// The same on a phone.
    pub gap_phone: u16,
    /// Above and below a card's words, inside its ground.
    pub card_pad_y: u16,
    /// Left and right of a card's words, inside its ground.
    pub card_pad_x: u16,
    /// The widest a card grows in a wide conversation.
    pub card_max: u16,
    /// Between a message's words and the mark that its session saw it, wherever
    /// `zirc_chat::chat::LineSeen` says the mark stands (after the last word, or past the
    /// words' column on a phone): small, so the mark keeps air at a phone's edge (the
    /// design review, 6 Dec 2026).
    pub seen_gap: u16,
}

impl MessageSpace {
    /// Every value, by its name in `tokens.json`.
    #[must_use]
    pub fn all(&self) -> [(&'static str, u16); 6] {
        [
            ("gap-desktop", self.gap_desktop),
            ("gap-phone", self.gap_phone),
            ("card-pad-y", self.card_pad_y),
            ("card-pad-x", self.card_pad_x),
            ("card-max", self.card_max),
            ("seen-gap", self.seen_gap),
        ]
    }
}

/// The fill an event card takes on each ground a conversation sits on, by role, so it shows
/// with no outline (the user's choice, 1 Dec 2026: "soft ground, no outline"), decided here
/// once for every app: on the conversation's own surface (the web, the Mac) the soft
/// `card-ground`; on the darker `ground` (the phones) the raised surface.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct CardFill {
    /// On `surface-chat`.
    pub surface_chat: String,
    /// On `ground`.
    pub ground: String,
}

impl CardFill {
    /// Each conversation ground and the role a card takes on it, by their names in
    /// `tokens.json`.
    #[must_use]
    pub fn all(&self) -> [(&'static str, &str); 2] {
        [
            ("surface-chat", self.surface_chat.as_str()),
            ("ground", self.ground.as_str()),
        ]
    }
}

/// The tones a callout card is drawn in, by their roles: zirc-proto's `woke::Tone::role`s.
pub const CALLOUT_TONES: [&str; 5] = ["ok", "warning", "error", "agent", "muted"];

/// The office's sidebar's rhythm, in points, one for every app's sidebar (the user's word, 30 Nov
/// 2026: rows hugging, a section's last line against the next heading).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct SidebarSpace {
    /// Above a section's heading: between one section and the next.
    pub section: u16,
    /// From a heading to its first row.
    pub head: u16,
    /// Between two rows.
    pub row: u16,
    /// Above and below a row's words, every row alike.
    pub pad: u16,
    /// How wide the sidebar is until the person drags it (the web's frame, oss/web's office-frame.css and resizer.tsx).
    pub width: u16,
    /// How far the pane beside it sits in from the window's edges, on the sidebar's ground.
    pub inset: u16,
    /// How wide what's beside a conversation is (its details, or search) until the person drags it.
    pub beside: u16,
}

impl SidebarSpace {
    /// Every value, by its name in `tokens.json`.
    #[must_use]
    pub fn all(&self) -> [(&'static str, u16); 7] {
        [
            ("section", self.section),
            ("head", self.head),
            ("row", self.row),
            ("pad", self.pad),
            ("width", self.width),
            ("inset", self.inset),
            ("beside", self.beside),
        ]
    }
}

/// Small marks' sizes, in points, one in every app. Beside words (the user's choice, 1 Dec 2026,
/// with the design review: the web's `▾` was a text glyph, about 6 px in its font): a `chevron`
/// after a word that opens something (the office's name, "N more rooms", a heading's ›), at
/// `chevron-weight`, and a `fold`'s arrow before a section's heading. The web draws them as SVG
/// (`--zirc-icon-*`), the iPhone and the Mac as SF Symbols (`Theme.icon`), Android as vectors.
/// And a row's ⋯ (the user's choices, 2 Dec 2026: row menu A, "make the kebab
/// menu smaller"): a row keeps a `more-column` for its ⋯ whether or not it shows, so it never
/// covers text; the ⋯ is a `more-button` square centred in it, with the control radius, drawn
/// as three dots `more-dot` across and `more-dot-gap` apart in the muted ink, never a glyph;
/// a menu's line icons are `menu` square.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct IconSizes {
    /// A chevron's size, down or right.
    pub chevron: f32,
    /// A chevron's weight, as a font's: 600, semibold.
    pub chevron_weight: f32,
    /// A fold's arrow, before a section's heading, the board's sections too.
    pub fold: f32,
    /// The column a row keeps at its end for its ⋯.
    pub more_column: f32,
    /// The ⋯'s button, square.
    pub more_button: f32,
    /// Each of its dots, across.
    pub more_dot: f32,
    /// Between two dots.
    pub more_dot_gap: f32,
    /// The round ground of a badge's corner ⋯ on the board, a finger's size.
    pub more_badge: f32,
    /// A menu item's line icon, square.
    pub menu: f32,
}

impl IconSizes {
    /// Every value, by its name in `tokens.json`.
    #[must_use]
    pub fn all(&self) -> [(&'static str, f32); 9] {
        [
            ("chevron", self.chevron),
            ("chevron-weight", self.chevron_weight),
            ("fold", self.fold),
            ("more-column", self.more_column),
            ("more-button", self.more_button),
            ("more-dot", self.more_dot),
            ("more-dot-gap", self.more_dot_gap),
            ("more-badge", self.more_badge),
            ("menu", self.menu),
        ]
    }
}

/// The selected row of a wide sidebar, one look in every app that has one (the user, 2 Dec
/// 2026: "It blends with the rest, just a shadow underneath"; look A, the design review's pick):
/// the row sits on the raised surface (`surface-raised`) with the small lift (`elevation.e1`),
/// a thin outline in `rule-strong` at `outline` of its strength, `outline-width` wide, and a
/// bar in the accent as a fill (`signal-fill`) at the sidebar's edge beside it, `bar` wide, inset `bar-inset`
/// from the row's top and bottom, its inner corners rounded by `bar-radius`. A lit heading
/// takes the card without the bar. Names keep their weight: bold is for unread alone. Phones
/// show no selection in their list.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct SelectedRow {
    /// How strongly `rule-strong` draws its outline: 0.75.
    pub outline: f32,
    /// How wide its outline is.
    pub outline_width: f32,
    /// How wide the accent bar beside it is.
    pub bar: f32,
    /// How far the bar stops short of the row's top and bottom.
    pub bar_inset: f32,
    /// The bar's inner corners.
    pub bar_radius: f32,
}

impl SelectedRow {
    /// Every value, by its name in `tokens.json`.
    #[must_use]
    pub fn all(&self) -> [(&'static str, f32); 5] {
        [
            ("outline", self.outline),
            ("outline-width", self.outline_width),
            ("bar", self.bar),
            ("bar-inset", self.bar_inset),
            ("bar-radius", self.bar_radius),
        ]
    }
}

/// A row's menu (row menu A, the user's choice of 2 Dec 2026): a tight popover, or a short
/// sheet on a phone, headed by the row's picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct MenuSpace {
    /// Inside the popover, all round.
    pub pad: u16,
    /// An item's height on a computer.
    pub item: u16,
    /// An item's height on a phone, a finger's.
    pub item_phone: u16,
    /// The header's picture, square.
    pub picture: u16,
    /// A phone narrower than this, in points, has a private conversation's Search as its
    /// header's ⋯ menu's first item, not a button beside it, so the line under the name
    /// fits (the user's choice, 5 Dec 2026: "only on narrow phones"). Android reads it; the
    /// iPhone puts Search inside at every width, as its bar's title slot is narrower.
    pub search_inside_below: u16,
}

impl MenuSpace {
    /// Every value, by its name in `tokens.json`.
    #[must_use]
    pub fn all(&self) -> [(&'static str, u16); 5] {
        [
            ("pad", self.pad),
            ("item", self.item),
            ("item-phone", self.item_phone),
            ("picture", self.picture),
            ("search-inside-below", self.search_inside_below),
        ]
    }
}

/// Avatar sizes by place, in points.
///
/// A list's size ([`AvatarSizes::desktop_list`], [`AvatarSizes::phone_list`]) is also the
/// width of the list's face column: within one section every row's name starts on the same
/// edge, the one a two-line row's face leaves, and a row with a smaller face, as a person's
/// one-line row, keeps that face centred in the column (the design review, 6 Dec 2026). No
/// app types a second inset for the one-line row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct AvatarSizes {
    /// In a reply's quote.
    pub quote: u16,
    /// In an Active now row.
    pub active_now: u16,
    /// In the desktop's conversation list.
    pub desktop_list: u16,
    /// In the members list.
    pub members: u16,
    /// In a phone's conversation list.
    pub phone_list: u16,
    /// In a conversation's header on a phone: smaller than its two lines, the name's and the
    /// one under it, as layout A's mock has it (the user's word, 4 Dec 2026: as tall as both,
    /// 42, was a bit too big).
    pub phone_header: u16,
    /// In a conversation's header on a wide layout (web chat, zirc.dev, the Mac): 0, none, as
    /// the sidebar beside it already shows the picture (the user's choice, 4 Dec 2026). Every
    /// app reads it, never a branch of its own; phones keep [`AvatarSizes::phone_header`]. The Apple apps
    /// read the pair as they read every desktop-/phone- size (Platform.avatarPlace).
    pub desktop_header: u16,
    /// Beside a message on the desktop: the picture at a run's start, and the column a
    /// carried-on line's time sits in under it, every conversation alike (the user's choice,
    /// 4 Dec 2026, layout A), so wide enough for `00:00` at the caption's size.
    pub desktop_message: u16,
    /// The same on a phone.
    pub phone_message: u16,
    /// On a profile card.
    pub profile: u16,
    /// In the head of a profile sheet, a person's, a coworker's or an agent's alike (the
    /// profile sheet, 3 Dec 2026).
    pub sheet: u16,
    /// How far each face in a row of overlapping faces, as a room's Here now strip, sits over
    /// the one before it. Not a size, though it's listed with them so every app has it as it
    /// has those: CSS `--zirc-avatar-stack-overlap`, Swift `Design.avatar["stack-overlap"]`,
    /// Android `R.dimen.zirc_avatar_stack_overlap`.
    pub stack_overlap: u16,
    /// The ring of the ground around each of those faces, so one that overlaps the next
    /// stands off it (the design review, 6 Dec 2026).
    pub stack_ring: u16,
}

impl AvatarSizes {
    /// Whether a wide layout's conversation header draws its picture, as CSS says it, which
    /// can't hide by a size: `display: var(--zirc-avatar-desktop-header-display)`.
    #[must_use]
    pub fn desktop_header_display(&self) -> &'static str {
        if self.desktop_header == 0 {
            "none"
        } else {
            "flex"
        }
    }

    /// Whether a conversation header's line draws the at-work dot, by the header's place
    /// (`desktop-header`, `phone-header`). The rule (the user's choice, 5 Dec 2026, "keep the
    /// face's mark": a header says presence once): the line's dot shows only where the
    /// header's face carries no mark. `true` where the header draws no face, so nothing
    /// carries the mark and the line keeps its dot; `false` where it draws one, whose mark is
    /// then the one sign of presence, in its tone, and the line has its dot only if that face
    /// carries none. Every app reads it,
    /// never a branch of its own: web as `--zirc-header-line-dot-desktop-header` and
    /// `-phone-header` (`inline-block` or `none`), the Apple apps as `Design.headerLineDot`,
    /// Android as `R.bool.zirc_header_line_dot_phone_header`.
    #[must_use]
    pub fn header_line_dot(&self) -> [(&'static str, bool); 2] {
        [
            ("desktop-header", self.desktop_header == 0),
            ("phone-header", self.phone_header == 0),
        ]
    }

    /// Every size, by its name in `tokens.json`.
    #[must_use]
    pub fn all(&self) -> [(&'static str, u16); 13] {
        [
            ("quote", self.quote),
            ("active-now", self.active_now),
            ("desktop-list", self.desktop_list),
            ("members", self.members),
            ("phone-list", self.phone_list),
            ("phone-header", self.phone_header),
            ("desktop-header", self.desktop_header),
            ("desktop-message", self.desktop_message),
            ("phone-message", self.phone_message),
            ("profile", self.profile),
            ("sheet", self.sheet),
            ("stack-overlap", self.stack_overlap),
            ("stack-ring", self.stack_ring),
        ]
    }
}

/// A shadow: straight down by `y`, blurred by `blur`, in points, in each mode's colour.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shadow {
    /// How far down.
    pub y: u16,
    /// How blurred.
    pub blur: u16,
    /// On the light theme.
    pub light: ShadowColour,
    /// On the dark theme.
    pub dark: ShadowColour,
}

impl Shadow {
    /// Its colour on `mode`'s theme.
    #[must_use]
    pub fn colour(&self, mode: Mode) -> ShadowColour {
        match mode {
            Mode::Dark => self.dark,
            Mode::Light => self.light,
        }
    }
}

/// A shadow's colour.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShadowColour {
    /// Its colour.
    pub rgb: Rgb,
    /// How opaque, from 0 to 1.
    pub alpha: f32,
}

/// The shadows.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Elevations {
    /// Hover bars and menus.
    pub e1: Shadow,
    /// Popovers and sheets.
    pub e2: Shadow,
}

impl Elevations {
    /// Every shadow, by its name in `tokens.json`.
    #[must_use]
    pub fn all(&self) -> [(&'static str, Shadow); 2] {
        [("e1", self.e1), ("e2", self.e2)]
    }
}

/// How a callout is drawn in its tone ([`Design::callout`]).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct CalloutLook {
    /// The tone's share of a callout card's ground.
    pub tint: f32,
    /// The tone's share of its border.
    pub border: f32,
    /// A wake's edge, in points.
    pub edge: u16,
}

/// How long things take, in milliseconds, and how they ease.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Motion {
    /// Hover and press.
    pub fast_ms: u16,
    /// Selection and fades.
    pub medium_ms: u16,
    /// Sheets.
    pub slow_ms: u16,
    /// How long the message the person arrived at, by a link, a search's result, a
    /// notification or a reply's quote, stays filled with [`Theme::arrived_ground`] once
    /// it's in view, before the fill fades over [`Self::reveal_fade_ms`]. With reduced
    /// motion, it holds as long and then goes at once, and the scroll to it jumps.
    pub reveal_hold_ms: u16,
    /// How long that highlight takes to fade.
    pub reveal_fade_ms: u16,
    /// The easing, as a cubic Bézier's control points.
    pub easing: [f32; 4],
}

/// Buttons.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Buttons {
    /// Their height on each platform, in points: a phone's is its hit target.
    pub height: ButtonHeights,
    /// Their corner radius, by its name in [`Radii`].
    pub radius: String,
    /// Their label's weight.
    pub weight: u16,
    /// Each style's colours.
    pub styles: ButtonStyles,
}

impl Buttons {
    /// Their corner radius, in points.
    ///
    /// # Panics
    ///
    /// Never: a test checks the name is a radius's.
    #[must_use]
    pub fn radius_pt(&self) -> u16 {
        Design::get()
            .radius
            .all()
            .into_iter()
            .find(|(name, _)| *name == self.radius)
            .map(|(_, radius)| radius)
            .expect("the button's radius is one of tokens.json's")
    }
}

/// A button's height on each platform, in points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonHeights {
    /// zirc for Mac.
    pub desktop: u16,
    /// The web.
    pub web: u16,
    /// The phones.
    pub phone: u16,
}

/// Each button style.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonStyles {
    /// The one thing to do: on [`Theme::signal_fill`].
    pub filled: ButtonStyle,
    /// Something to do, quieter: on [`Theme::tonal_ground`].
    pub tonal: ButtonStyle,
    /// A choice beside another: outlined.
    pub outline: ButtonStyle,
    /// The least: words, with a hover layer.
    pub ghost: ButtonStyle,
}

impl ButtonStyles {
    /// Every style, by its name in `tokens.json`.
    #[must_use]
    pub fn all(&self) -> [(&'static str, &ButtonStyle); 4] {
        [
            ("filled", &self.filled),
            ("tonal", &self.tonal),
            ("outline", &self.outline),
            ("ghost", &self.ghost),
        ]
    }
}

/// A button style's colours, each by its role's name in [`Theme::roles`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonStyle {
    /// Its ground; none for none.
    #[serde(default)]
    pub ground: Option<String>,
    /// Its label.
    pub text: String,
    /// Its border, a point wide; none for none.
    #[serde(default)]
    pub border: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tokens {
    colors: Colors,
    r#type: Type,
    avatar: Avatar,
    name: Name,
    character: Character,
    logo: Logo,
    design: Design,
    site: Site,
}

/// zirc.dev's own pages (its home, blog, docs and the rest, not an office's): the office's
/// colours and corners (the user's word, 6 Dec 2026: "cool everywhere"), with Newsreader heads
/// alone their own, emitted for `.zirc-paper` in [`css`].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Site {
    /// The face of the site's headings, as CSS lists it.
    pub display_family: String,
}

impl Site {
    /// zirc.dev's own pages' look.
    #[must_use]
    pub fn get() -> &'static Site {
        &TOKENS_PARSED.site
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct Colors {
    ground: Pair,
    panel: Pair,
    text: Pair,
    body: Pair,
    muted: Pair,
    section_label: Pair,
    faint: Pair,
    rule: Pair,
    rule_strong: Pair,
    edge: Pair,
    signal: Pair,
    signal_fill: Pair,
    on_signal: Pair,
    channel: Pair,
    ok: Pair,
    warning: Pair,
    error: Pair,
    agent: Pair,
    code_ground: Pair,
    mention_ground: Pair,
    pill_ground: Pair,
    arrived_ground: Pair,
    syntax_keyword: Pair,
    syntax_string: Pair,
    syntax_comment: Pair,
    syntax_number: Pair,
    syntax_type: Pair,
    syntax_function: Pair,
    syntax_added: Pair,
    syntax_removed: Pair,
    surface_ground: Pair,
    surface_sidebar: Pair,
    surface_chat: Pair,
    surface_raised: Pair,
    card_ground: Pair,
    surface_overlay: Pair,
    selected: Pair,
    badge: Pair,
    on_badge: Pair,
    mention_chip_ground: Pair,
    mention_chip_text: Pair,
    mention_edge: Pair,
    presence_here: Pair,
    presence_away: Pair,
    presence_busy: Pair,
    presence_gone: Pair,
    reaction_mine_ground: Pair,
    reaction_mine_border: Pair,
    reaction_mine_text: Pair,
    tonal_ground: Pair,
    tonal_text: Pair,
    tag_ground: Pair,
    clip_top: Pair,
    clip_bottom: Pair,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Pair {
    dark: Rgb,
    light: Rgb,
}

static TOKENS_PARSED: LazyLock<Tokens> = LazyLock::new(|| {
    serde_json::from_str(TOKENS).unwrap_or_else(|err| panic!("tokens.json: {err}"))
});

static THEMES: LazyLock<(Theme, Theme)> = LazyLock::new(|| themes(&TOKENS_PARSED.colors));

/// The dark and light themes from `c`.
fn themes(c: &Colors) -> (Theme, Theme) {
    let theme = |mode: Mode| {
        let pick = |pair: Pair| match mode {
            Mode::Dark => pair.dark,
            Mode::Light => pair.light,
        };
        let mut built = Theme {
            mode,
            ground: pick(c.ground),
            panel: pick(c.panel),
            text: pick(c.text),
            body: pick(c.body),
            muted: pick(c.muted),
            section_label: pick(c.section_label),
            faint: pick(c.faint),
            rule: pick(c.rule),
            rule_strong: pick(c.rule_strong),
            edge: pick(c.edge),
            signal: pick(c.signal),
            signal_fill: pick(c.signal_fill),
            on_signal: pick(c.on_signal),
            channel: pick(c.channel),
            ok: pick(c.ok),
            warning: pick(c.warning),
            error: pick(c.error),
            agent: pick(c.agent),
            code_ground: pick(c.code_ground),
            mention_ground: pick(c.mention_ground),
            pill_ground: pick(c.pill_ground),
            arrived_ground: pick(c.arrived_ground),
            syntax_keyword: pick(c.syntax_keyword),
            syntax_string: pick(c.syntax_string),
            syntax_comment: pick(c.syntax_comment),
            syntax_number: pick(c.syntax_number),
            syntax_type: pick(c.syntax_type),
            syntax_function: pick(c.syntax_function),
            syntax_added: pick(c.syntax_added),
            syntax_removed: pick(c.syntax_removed),
            surface_ground: pick(c.surface_ground),
            surface_sidebar: pick(c.surface_sidebar),
            surface_chat: pick(c.surface_chat),
            surface_raised: pick(c.surface_raised),
            card_ground: pick(c.card_ground),
            surface_overlay: pick(c.surface_overlay),
            selected: pick(c.selected),
            badge: pick(c.badge),
            on_badge: pick(c.on_badge),
            mention_chip_ground: pick(c.mention_chip_ground),
            mention_chip_text: pick(c.mention_chip_text),
            mention_edge: pick(c.mention_edge),
            presence_here: pick(c.presence_here),
            presence_away: pick(c.presence_away),
            presence_busy: pick(c.presence_busy),
            presence_gone: pick(c.presence_gone),
            reaction_mine_ground: pick(c.reaction_mine_ground),
            reaction_mine_border: pick(c.reaction_mine_border),
            reaction_mine_text: pick(c.reaction_mine_text),
            tonal_ground: pick(c.tonal_ground),
            tonal_text: pick(c.tonal_text),
            tag_ground: pick(c.tag_ground),
            clip_top: pick(c.clip_top),
            clip_bottom: pick(c.clip_bottom),
            // Worked out below, from the card fills and the warning.
            asking_fill_on_surface_chat: pick(c.warning),
            asking_fill_on_ground: pick(c.warning),
        };
        let design = &TOKENS_PARSED.design;
        let asking = |fill: &str| {
            let fill = built
                .role(fill)
                .unwrap_or_else(|| panic!("tokens.json: card-fill names no role {fill}"));
            fill.mixed(built.warning, design.callout.tint)
        };
        // From the soft card ground on either: mixed from the phones' raised fill, it all but
        // vanished on their ground (#F3ECDF on #F6F1E8, the design review, 3 Dec 2026).
        let on_chat = asking(&design.card_fill.surface_chat);
        let on_ground = on_chat;
        built.asking_fill_on_surface_chat = on_chat;
        built.asking_fill_on_ground = on_ground;
        built
    };
    (theme(Mode::Dark), theme(Mode::Light))
}

/// The parts a hue is drawn with in `mode`, as variables: a person's name's HSL
/// `--zirc-name-saturation` and `-lightness`, and a coworker's ground's OKLCH
/// `--zirc-character-lightness` and `-chroma` ([`Character::css`]).
fn hued_css(mode: Mode, indent: &str) -> String {
    let name = Name::get();
    let character = Character::get().ground(mode);
    let mark = match mode {
        Mode::Dark => Character::get().mark.dark,
        Mode::Light => Character::get().mark.light,
    };
    format!(
        "{indent}--zirc-name-saturation: {}%;\n{indent}--zirc-name-lightness: {}%;\n\
         {indent}--zirc-character-lightness: {};\n{indent}--zirc-character-chroma: {};\n\
         {indent}--zirc-character-mark-lightness: {};\n{indent}--zirc-character-mark-chroma: {};\n",
        percent(name.saturation),
        percent(name.lightness(mode)),
        character.lightness,
        character.chroma,
        mark.lightness,
        mark.chroma,
    )
}

/// The web stylesheet: the fonts, type, and each role as a custom property such as
/// `--zirc-signal`, light unless the system or `data-theme="dark"` on the root says dark.
#[must_use]
pub fn css() -> String {
    let ty = Type::get();
    let avatar = Avatar::get();
    let mut css = String::from(
        "/* zirc's theme, generated from tokens.json by zirc-theme: don't edit it here.\n   \
         Rewrite it with: bazel run //crates/zirc-theme:css > oss/crates/zirc-theme/zirc-theme.css\n   \
         JetBrains Mono is under the SIL Open Font License: fonts/OFL.txt; Inter, too:\n   \
         fonts/Inter-OFL.txt. */\n",
    );
    let design = Design::get();
    let faces = fonts::WEB
        .iter()
        .map(|face| (ty.family.as_str(), face))
        .chain(
            fonts::UI_WEB
                .iter()
                .map(|face| (design.ui_family.as_str(), face)),
        );
    for (family, (file, weight, style, ttf)) in faces {
        let name = file.trim_end_matches(".woff2");
        let rest = fonts::rest(ttf);
        for (part, range) in [("latin", fonts::LATIN), ("rest", rest.as_str())] {
            let _ = write!(
                css,
                "\n@font-face {{\n  font-family: \"{family}\";\n  font-style: {style};\n  \
                 font-weight: {weight};\n  font-display: swap;\n  \
                 src: url(\"fonts/{name}-{part}.woff2\") format(\"woff2\");\n  \
                 unicode-range: {range};\n}}\n",
            );
        }
    }
    let roles = |theme: &Theme, indent: &str| {
        let mut out = theme
            .roles()
            .iter()
            .fold(String::new(), |mut out, (role, rgb)| {
                let _ = writeln!(out, "{indent}--zirc-{role}: {};", rgb.hex());
                out
            });
        for (role, rgb) in theme.callouts() {
            let _ = writeln!(out, "{indent}--zirc-{role}: {};", rgb.hex());
        }
        out.push_str(&hued_css(theme.mode, indent));
        for (name, shadow) in design.elevation.all() {
            let colour = shadow.colour(theme.mode);
            let _ = writeln!(
                out,
                "{indent}--zirc-elevation-{name}: 0 {}px {}px rgba({}, {}, {}, {});",
                shadow.y, shadow.blur, colour.rgb.r, colour.rgb.g, colour.rgb.b, colour.alpha,
            );
        }
        out
    };
    let _ = write!(
        css,
        "\n:root {{\n  color-scheme: light dark;\n  \
         --zirc-font: \"{}\", {};\n  --zirc-font-mono: var(--zirc-font);\n  \
         --zirc-font-ui: {}, {};\n  --zirc-label-tracking: {}em;\n  --zirc-radius: {}px;\n{}{}{}{}}}\n",
        ty.family,
        ty.fallback,
        ty.ui,
        ty.ui_fallback,
        ty.label_tracking_em,
        ty.radius_px,
        avatar.css(),
        Character::get().root_css(),
        scales(design),
        roles(Theme::light(), "  "),
    );
    let _ = write!(
        css,
        "\n@media (prefers-color-scheme: dark) {{\n  :root:not([data-theme=\"light\"]) {{\n    \
         color-scheme: dark;\n{}  }}\n}}\n",
        roles(Theme::dark(), "    "),
    );
    let _ = write!(
        css,
        "\n:root[data-theme=\"dark\"] {{\n  color-scheme: dark;\n{}}}\n\n\
         :root[data-theme=\"light\"] {{\n  color-scheme: light;\n}}\n",
        roles(Theme::dark(), "  "),
    );
    let _ = write!(
        css,
        "\n.zirc-label {{\n  text-transform: {};\n  letter-spacing: var(--zirc-label-tracking);\n}}\n",
        ty.label_case
    );
    css.push_str(&paper());
    css.push_str(&labels(design));
    css.push_str(&Character::get().css());
    css.push_str(&phone_scale(design));
    let _ = write!(
        css,
        "\n@media (prefers-reduced-motion: reduce) {{\n  :root {{\n    \
         --zirc-motion-fast: 0ms;\n    --zirc-motion-medium: 0ms;\n    --zirc-motion-slow: 0ms;\n    \
         --zirc-reveal-fade: 0ms;\n  }}\n}}\n",
    );
    css
}

/// The wordmark's height in a page's header ([`Logo::wordmark_height`]), in points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WordmarkHeight {
    /// On a computer.
    pub desktop: u16,
    /// Under a phone's width ([`PHONE_MAX_WIDTH`]).
    pub phone: u16,
}

/// Section labels, with their marker, and tags, as classes every page can take.
fn labels(design: &Design) -> String {
    let mut css = String::new();
    let _ = write!(
        css,
        "\n.zirc-section-label {{\n  font-family: var(--zirc-section-label-font);\n  \
         font-weight: var(--zirc-text-section-label-weight);\n  text-transform: {};\n  \
         letter-spacing: var(--zirc-section-label-tracking);\n  color: var(--zirc-section-label);\n}}\n\n\
         .zirc-section-label::before {{\n  content: \"\";\n  display: inline-block;\n  \
         width: var(--zirc-section-label-marker);\n  height: var(--zirc-section-label-marker);\n  \
         margin-right: 0.6em;\n  vertical-align: 0.1em;\n  background: var(--zirc-signal);\n}}\n\n\
         .zirc-tag {{\n  text-transform: {};\n  letter-spacing: {}em;\n}}\n",
        design.section_label_case, design.tag_case, design.tag_tracking_em,
    );
    css
}

/// The faces of page titles and section labels, and the labels' tracking and marker.
fn faces(design: &Design, out: &mut String) {
    let _ = writeln!(
        out,
        "  --zirc-font-display: \"{}\", {};",
        design.display_family, design.ui_fallback
    );
    let face = if design.section_label_face == "mono" {
        "var(--zirc-font-mono)"
    } else {
        "var(--zirc-font-sans)"
    };
    let _ = writeln!(out, "  --zirc-section-label-font: {face};");
    let _ = writeln!(
        out,
        "  --zirc-section-label-tracking: {}em;",
        design.section_label_tracking_em
    );
    let _ = writeln!(
        out,
        "  --zirc-section-label-marker: {}px;",
        design.section_label_marker
    );
    let _ = writeln!(
        out,
        "  --zirc-caps-tracking: {}em;",
        design.caps_tracking_em
    );
    // A small capitals heading's whole font, said once: the caption's size and line at the
    // section label's weight, in the UI face.
    let _ = writeln!(
        out,
        "  --zirc-caps-font: var(--zirc-text-section-label-weight) var(--zirc-text-caption-size) / var(--zirc-text-caption-line) var(--zirc-font-sans);"
    );
}

/// Where zirc.dev's own look ([`Site`]) holds: a page marked `.zirc-paper` that doesn't hold the
/// office app (`.zirc-office`), so an office's menus and dialogs, drawn outside its frame, are the
/// office's too. web/src/app/site-theme.css types it too, as CSS can't read a selector from a
/// variable: keep the two in step.
pub const PAPER: &str = ".zirc-paper:not(:has(.zirc-office))";

/// [`Site`]'s own under [`PAPER`]: its headings' face.
fn paper() -> String {
    format!(
        "\n{PAPER} {{\n  --zirc-font-display: {};\n}}\n",
        Site::get().display_family
    )
}

/// The phone scale under a phone's width ([`PHONE_MAX_WIDTH`]): each step that differs there,
/// as the custom properties every page already reads.
fn phone_scale(design: &Design) -> String {
    let mut out = format!("\n@media (max-width: {PHONE_MAX_WIDTH}px) {{\n  :root {{\n");
    for (name, style) in design.text.styles() {
        if let Some(phone) = style.phone {
            let _ = writeln!(out, "    --zirc-text-{name}-size: {}px;", phone.size);
            let _ = writeln!(out, "    --zirc-text-{name}-line: {}px;", phone.line);
        }
    }
    let _ = writeln!(
        out,
        "    --zirc-wordmark-height: {}px;",
        Logo::get().wordmark_height.phone
    );
    out.push_str("  }\n}\n");
    out
}

/// Avatar sizes by place, whether a wide layout's header draws its picture, and whether a
/// header's line draws its dot on each layout, as CSS variables.
fn avatars(out: &mut String, design: &Design) {
    for (name, size) in design.avatar.all() {
        let _ = writeln!(out, "  --zirc-avatar-{name}: {size}px;");
    }
    let display = design.avatar.desktop_header_display();
    let _ = writeln!(out, "  --zirc-avatar-desktop-header-display: {display};");
    for (place, dot) in design.avatar.header_line_dot() {
        let display = if dot { "inline-block" } else { "none" };
        let _ = writeln!(out, "  --zirc-header-line-dot-{place}: {display};");
    }
}

/// The design scales as the stylesheet's custom properties, in points as pixels:
/// `--zirc-text-caption-size`, `--zirc-space-3`, `--zirc-radius-card`, `--zirc-avatar-profile`,
/// `--zirc-motion-fast`, `--zirc-button-filled-ground` and the rest.
fn scales(design: &Design) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "  --zirc-font-sans: \"{}\", {};\n  --zirc-wordmark-height: {}px;",
        design.ui_family,
        design.ui_fallback,
        Logo::get().wordmark_height.desktop
    );
    faces(design, &mut out);
    let _ = writeln!(out, "  --zirc-state-hover: {};", design.state.hover);
    let _ = writeln!(out, "  --zirc-state-pressed: {};", design.state.pressed);
    for (name, style) in design.text.styles() {
        let _ = writeln!(out, "  --zirc-text-{name}-size: {}px;", style.size);
        let _ = writeln!(out, "  --zirc-text-{name}-line: {}px;", style.line);
        let _ = writeln!(out, "  --zirc-text-{name}-weight: {};", style.weight);
    }
    for (step, space) in design.space.iter().enumerate() {
        let _ = writeln!(out, "  --zirc-space-{}: {space}px;", step + 1);
    }
    let _ = writeln!(out, "  --zirc-page-width: {}rem;", design.page.width_rem);
    let _ = writeln!(out, "  --zirc-page-gutter: {}px;", design.page.gutter);
    let _ = writeln!(out, "  --zirc-page-office: {}px;", design.page.office);
    let _ = writeln!(out, "  --zirc-page-popover: {}px;", design.page.popover);
    let _ = writeln!(
        out,
        "  --zirc-sheet-width: calc(var(--zirc-page-width) - 2 * var(--zirc-page-gutter));"
    );
    for (name, radius) in design.radius.all() {
        let _ = writeln!(out, "  --zirc-radius-{name}: {radius}px;");
    }
    avatars(&mut out, design);
    for (name, space) in design.message.all() {
        let _ = writeln!(out, "  --zirc-message-{name}: {space}px;");
    }
    for (ground, fill) in design.card_fill.all() {
        let _ = writeln!(out, "  --zirc-card-fill-on-{ground}: var(--zirc-{fill});");
    }
    for (name, space) in design.sidebar.all() {
        let _ = writeln!(out, "  --zirc-sidebar-{name}: {space}px;");
    }
    let _ = writeln!(out, "  --zirc-presence-dot: {};", design.presence_dot);
    let _ = writeln!(out, "  --zirc-initials: {};", design.initials);
    let _ = writeln!(out, "  --zirc-presence-ring: {}px;", design.presence_ring);
    for (name, size) in design.icon.all() {
        // A weight is a number alone, as a font's: every other mark's size is in px.
        let unit = if name.ends_with("-weight") { "" } else { "px" };
        let _ = writeln!(out, "  --zirc-icon-{name}: {size}{unit};");
    }
    for (name, space) in design.menu.all() {
        let _ = writeln!(out, "  --zirc-menu-{name}: {space}px;");
    }
    for (name, value) in design.selected_row.all() {
        // Its outline's strength is a share, a number alone: every other is a length.
        let unit = if name == "outline" { "" } else { "px" };
        let _ = writeln!(out, "  --zirc-selected-row-{name}: {value}{unit};");
    }
    let callout = design.callout;
    let _ = writeln!(out, "  --zirc-callout-edge: {}px;", callout.edge);
    let _ = writeln!(out, "  --zirc-wash: {};", design.wash);
    let motion = design.motion;
    let _ = writeln!(out, "  --zirc-motion-fast: {}ms;", motion.fast_ms);
    let _ = writeln!(out, "  --zirc-motion-medium: {}ms;", motion.medium_ms);
    let _ = writeln!(out, "  --zirc-motion-slow: {}ms;", motion.slow_ms);
    // The message arrived at: its fill holds as long with reduced motion, and its fade is
    // none then (below).
    let _ = writeln!(out, "  --zirc-reveal-hold: {}ms;", motion.reveal_hold_ms);
    let _ = writeln!(out, "  --zirc-reveal-fade: {}ms;", motion.reveal_fade_ms);
    let [x1, y1, x2, y2] = motion.easing;
    let _ = writeln!(
        out,
        "  --zirc-easing: cubic-bezier({x1}, {y1}, {x2}, {y2});"
    );
    let button = &design.button;
    let _ = writeln!(out, "  --zirc-button-height: {}px;", button.height.web);
    let _ = writeln!(out, "  --zirc-button-radius: {}px;", button.radius_pt());
    let _ = writeln!(out, "  --zirc-button-weight: {};", button.weight);
    let role = |role: Option<&String>| {
        role.map_or_else(
            || "transparent".to_owned(),
            |role| format!("var(--zirc-{role})"),
        )
    };
    for (name, style) in button.styles.all() {
        let _ = writeln!(
            out,
            "  --zirc-button-{name}-ground: {};",
            role(style.ground.as_ref())
        );
        let _ = writeln!(
            out,
            "  --zirc-button-{name}-text: {};",
            role(Some(&style.text))
        );
        let _ = writeln!(
            out,
            "  --zirc-button-{name}-border: {};",
            role(style.border.as_ref())
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both themes, which the office, zirc.dev and the logo art all draw in.
    fn every_theme() -> [&'static Theme; 2] {
        [Theme::dark(), Theme::light()]
    }

    /// zirc.dev's own pages take the office's colours and corners (the user's word, 6 Dec 2026:
    /// "cool everywhere"): only their headings' face is their own.
    #[test]
    fn the_paper_scope_sets_only_its_headings_face() {
        let css = css();
        let paper = css
            .split(&format!("\n{PAPER} {{\n"))
            .nth(1)
            .and_then(|rest| rest.split("}\n").next())
            .expect("the paper block");
        assert_eq!(paper.matches("--zirc-").count(), 1, "{paper}");
        assert!(
            paper.contains("--zirc-font-display: \"Newsreader\""),
            "{paper}"
        );
    }

    /// A carried-on line's time sits in the picture's column, every conversation alike (the
    /// user's choice, 4 Dec 2026, layout A), so `00:00` at the caption's size fits it whole,
    /// never cut to `20:5`: four tabular digits at most 0.62 em each and a colon at 0.32 em,
    /// Inter's widest, on a computer and on a phone.
    #[test]
    fn a_message_pictures_column_fits_a_whole_time() {
        let design = Design::get();
        let caption = design.text.caption;
        let wide = |size: u16| f32::from(size) * (4. * 0.62 + 0.32);
        let phone = caption.phone.map_or(caption.size, |phone| phone.size);
        assert!(wide(caption.size) <= f32::from(design.avatar.desktop_message));
        assert!(wide(phone) <= f32::from(design.avatar.phone_message));
    }

    /// The roles that are read as text, and what they're read on.
    const TEXT: [&str; 9] = [
        "text",
        "body",
        "muted",
        "section-label",
        "signal",
        "channel",
        "ok",
        "warning",
        "error",
    ];

    fn role(theme: &Theme, name: &str) -> Rgb {
        theme
            .roles()
            .into_iter()
            .find(|(n, _)| *n == name)
            .unwrap()
            .1
    }

    #[test]
    fn reads_the_tokens() {
        assert_eq!(Theme::dark().signal.hex(), "#7AA7FF");
        assert_eq!(Theme::light().ok.hex(), "#107640");
        assert_eq!(Theme::light().on_signal.hex(), "#FFFFFF");
        assert_eq!(Theme::of(Mode::Light).mode, Mode::Light);
        let ty = Type::get();
        assert_eq!(ty.family, "JetBrains Mono");
        assert_eq!(ty.label("channels"), "CHANNELS");
        assert!(Rgb::try_from("#12345".to_owned()).is_err());
    }

    #[test]
    fn a_desk_pictures_room_is_its_characters_ground_lighter_on_the_wall_and_darker_on_the_floor() {
        let character = Character::get();
        for hue in (0..360_u16).map(f32::from) {
            let (ground, room) = (character.colour(Mode::Light, hue), character.room(hue));
            let light = |c: Rgb| c.luminance();
            assert!(light(room.wall) > light(ground), "the wall at {hue}");
            assert!(
                light(room.skirting) < light(ground),
                "the skirting at {hue}"
            );
            assert!(
                light(room.floor) < light(room.skirting),
                "the floor at {hue}"
            );
        }
        // The engine reads them by whole degrees, each wall, skirting and floor.
        let js = character.rooms_js();
        assert!(js.starts_with("window.ROOMS = [[0x") && js.ends_with("]];\n"));
        assert_eq!(js.matches("], [").count(), 359);
    }

    #[test]
    fn a_tools_mark_reads_on_its_sessions_ground_on_every_hue() {
        // WCAG's 3:1 for a graphic, against the lit ground's lightest and darkest parts.
        let character = Character::get();
        for mode in [Mode::Light, Mode::Dark] {
            for hue in (0..360_u16).step_by(5).map(f32::from) {
                let lit = character.lit(mode, hue);
                let mark = character.mark_colour(mode, hue);
                for ground in [lit.centre, lit.ground, lit.edge] {
                    let contrast = mark.contrast(ground);
                    assert!(
                        contrast >= 3.,
                        "{mode:?} at {hue}: {mark:?} on {ground:?} is {contrast:.2}"
                    );
                }
            }
        }
        assert!(css().contains(".zirc-character-mark {"));
        assert!(css().contains("--zirc-character-mark-lightness: 0.42;"));
        assert!(css().contains("--zirc-character-round-scale: 86%;"));
    }

    #[test]
    fn a_characters_ground_is_the_colour_a_browser_draws() {
        // Chrome's own `oklch(from hsl(H 100% 50%) L C h)`, read back from a canvas.
        for (hue, lightness, chroma, oklch_hue, (r, g, b)) in [
            (0., 0.84, 0.075, 29.2346, (248, 185, 174)),
            (60., 0.84, 0.075, 109.756, (205, 207, 150)),
            (120., 0.84, 0.075, 142.489, (175, 216, 171)),
            (240., 0.84, 0.075, 264.051, (178, 203, 252)),
            (30., 0.45, 0.06, 52.7703, (112, 76, 53)),
            (270., 0.39, 0.07, 293.779, (71, 61, 103)),
            (180., 0.9, 0.075, 194.767, (162, 238, 237)),
        ] {
            assert!(
                (Character::oklch_hue(hue) - oklch_hue).abs() < 0.05,
                "{hue}"
            );
            let drawn = Rgb::oklch(lightness, chroma, oklch_hue);
            for (ours, theirs) in [(drawn.r, r), (drawn.g, g), (drawn.b, b)] {
                assert!(
                    ours.abs_diff(theirs) <= 1,
                    "{hue}: {drawn:?} for ({r}, {g}, {b})"
                );
            }
        }
    }

    #[test]
    fn every_characters_ground_stays_in_srgb() {
        let character = Character::get();
        for mode in [Mode::Light, Mode::Dark] {
            let (ground, light) = (character.ground(mode), character.light_source);
            let stops = [
                (
                    ground.lightness + light.lift,
                    ground.chroma + light.lift_chroma,
                ),
                (ground.lightness, ground.chroma),
                (ground.lightness - light.edge, ground.chroma),
            ];
            for hue in (0..360u16).step_by(5) {
                let h = Character::oklch_hue(f32::from(hue));
                for (l, c) in stops {
                    let channels = oklab::srgb(l, c, h);
                    let inside = channels.iter().all(|ch| (-0.002..=1.002).contains(ch));
                    assert!(inside, "{mode:?} {hue}: {channels:?} at {l} {c}");
                }
            }
        }
    }

    #[test]
    fn a_characters_ground_is_lit_from_behind() {
        let character = Character::get();
        let sum = |rgb: Rgb| u16::from(rgb.r) + u16::from(rgb.g) + u16::from(rgb.b);
        for mode in [Mode::Light, Mode::Dark] {
            let lit = character.lit(mode, 210.);
            assert_eq!(lit.ground, character.colour(mode, 210.));
            assert!(sum(lit.centre) > sum(lit.ground), "{mode:?}");
            assert!(sum(lit.edge) < sum(lit.ground), "{mode:?}");
        }
        let css = css();
        assert!(css.contains(
            "background: radial-gradient(circle at 50% 38%, oklch(from hsl(var(--zirc-hue) 100% 50%) \
             calc(var(--zirc-character-lightness) + 0.05) calc(var(--zirc-character-chroma) - 0.025) h), "
        ));
        assert!(css.contains("--zirc-character-lightness: 0.84;"));
        assert!(css.contains("--zirc-character-chroma: 0.06;"));
    }

    #[test]
    fn a_callouts_fill_reads_and_its_edge_shows_on_each_ground() {
        for theme in every_theme() {
            for (ground, _) in Design::get().card_fill.all() {
                for tone in CALLOUT_TONES {
                    let fill = theme.role(&format!("callout-{tone}-on-{ground}")).unwrap();
                    let edge = theme
                        .role(&format!("callout-edge-{tone}-on-{ground}"))
                        .unwrap();
                    let on = role(theme, ground);
                    assert_ne!(
                        edge, on,
                        "{:?}: a {tone} callout's edge on {ground}",
                        theme.mode
                    );
                    // Its words, a card's lines, read at AA on its fill.
                    for words in ["text", "body"] {
                        let ratio = role(theme, words).contrast(fill);
                        assert!(
                            ratio >= 4.5,
                            "{:?} {words} on a {tone} callout on {ground}: {ratio:.2}",
                            theme.mode
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_cards_fill_is_a_role_and_shows_on_its_conversations_ground() {
        for theme in every_theme() {
            for (ground, fill) in Design::get().card_fill.all() {
                let (on, card) = (role(theme, ground), role(theme, fill));
                assert_ne!(on, card, "{:?}: a card on {ground} vanishes", theme.mode);
                // A question waiting on the person is warmer than the card fill it's mixed from.
                let asking = role(theme, &format!("asking-fill-on-{ground}"));
                assert_ne!(asking, card, "{:?}: an asking card on {ground}", theme.mode);
                // And it shows on its ground, not three steps from it.
                let apart = [(asking.r, on.r), (asking.g, on.g), (asking.b, on.b)]
                    .into_iter()
                    .map(|(a, b)| u16::from(a.abs_diff(b)))
                    .sum::<u16>();
                assert!(
                    apart >= 30,
                    "{:?}: an asking card vanishes on {ground}: {apart}",
                    theme.mode
                );
                // What a question card says on it reads at AA: its words, what each answer
                // does, its note, and "Asked you" in the warning colour.
                for words in ["text", "body", "muted", "warning"] {
                    let ratio = role(theme, words).contrast(asking);
                    assert!(
                        ratio >= 4.5,
                        "{:?} {words} on asking-fill-on-{ground}: {ratio:.2}",
                        theme.mode
                    );
                }
            }
        }
    }

    #[test]
    fn every_text_role_reads_on_its_ground_and_panel() {
        let mut failures = Vec::new();
        for theme in every_theme() {
            let pairs = TEXT
                .iter()
                .flat_map(|text| [(*text, "ground"), (*text, "panel")])
                .chain([("on-signal", "signal-fill")]);
            for (fg, bg) in pairs {
                let ratio = role(theme, fg).contrast(role(theme, bg));
                if ratio < 4.5 {
                    failures.push(format!("{:?} {fg} on {bg}: {ratio:.2}", theme.mode));
                }
            }
        }
        assert!(failures.is_empty(), "below 4.5:1: {failures:?}");
    }

    #[test]
    fn code_and_mentions_read_on_their_grounds() {
        let mut failures = Vec::new();
        for theme in every_theme() {
            let pairs = [
                "syntax-keyword",
                "syntax-string",
                "syntax-comment",
                "syntax-number",
                "syntax-type",
                "syntax-function",
                "syntax-added",
                "syntax-removed",
                "body",
                "text",
            ]
            .map(|fg| (fg, "code-ground"))
            .into_iter()
            .chain([
                ("body", "mention-ground"),
                ("text", "pill-ground"),
                ("signal", "pill-ground"),
            ]);
            for (fg, bg) in pairs {
                let ratio = role(theme, fg).contrast(role(theme, bg));
                if ratio < 4.5 {
                    failures.push(format!("{:?} {fg} on {bg}: {ratio:.2}", theme.mode));
                }
            }
        }
        assert!(failures.is_empty(), "below 4.5:1: {failures:?}");
    }

    #[test]
    fn the_stylesheet_is_up_to_date() {
        assert!(
            CSS == css(),
            "zirc-theme.css is out of date with tokens.json; rewrite it with:\n  \
             bazel run //crates/zirc-theme:css > oss/crates/zirc-theme/zirc-theme.css"
        );
        for (file, ..) in fonts::WEB.iter().chain(&fonts::UI_WEB) {
            let name = file.trim_end_matches(".woff2");
            assert!(CSS.contains(&format!("fonts/{name}-latin.woff2")));
            assert!(CSS.contains(&format!("fonts/{name}-rest.woff2")));
        }
        // Nothing from anyone else's servers.
        assert!(!CSS.contains("http"));
    }

    #[test]
    fn a_fonts_rest_is_what_it_has_beyond_latin() {
        let rest = fonts::rest(fonts::UI_STATIC[0]);
        // Cyrillic, Greek and Vietnamese, and never Latin again or an emoji it can't draw.
        for has in ["U+0410", "U+0391", "U+1EBF"] {
            assert!(
                rest.split(", ").any(|range| covers(range, has)),
                "{has} in {rest}"
            );
        }
        for not in ["U+0041", "U+2713", "U+276F", "U+1F44D"] {
            assert!(
                !rest.split(", ").any(|range| covers(range, not)),
                "{not} in {rest}"
            );
        }
    }

    fn covers(range: &str, point: &str) -> bool {
        let hex = |s: &str| u32::from_str_radix(s.trim_start_matches("U+"), 16).unwrap();
        let (start, end) = range.split_once('-').unwrap_or((range, range));
        (hex(start)..=hex(end.trim_start_matches("U+"))).contains(&hex(point))
    }

    #[test]
    fn a_faces_initials_are_a_third_of_it() {
        assert!((Design::get().initials - 1.0 / 3.0).abs() < 0.001);
        assert!(css().contains("--zirc-initials: 0.3333;"));
    }

    #[test]
    fn reads_the_design_scales() {
        let design = Design::get();
        assert_eq!(design.ui_family, "Inter");
        assert_eq!(
            design.text.body_desktop,
            TextStyle {
                size: 14,
                line: 21,
                weight: 400,
                phone: None
            }
        );
        assert_eq!(design.section_label_case, "uppercase");
        assert_eq!(design.space, [4, 8, 12, 16, 20, 24, 32]);
        assert_eq!(design.radius.card, 0);
        assert_eq!(design.button.radius_pt(), 0);
        assert_eq!(design.avatar.profile, 80);
        assert!((design.elevation.e2.colour(Mode::Dark).alpha - 0.5).abs() < f32::EPSILON);
        assert_eq!(design.motion.fast_ms, 120);
        assert_eq!(design.motion.reveal_hold_ms, 2000);
    }

    #[test]
    fn a_headers_picture_is_smaller_than_its_two_lines() {
        let design = Design::get();
        let text = &design.text;
        assert!(
            design.avatar.phone_header
                < text.list_title.on_phone().line + text.secondary.on_phone().line
        );
    }

    #[test]
    fn a_headers_line_has_its_dot_only_where_the_header_has_no_picture() {
        // A desk's header says presence once (the user's choice, 5 Dec 2026): the wide
        // layout, with no picture, keeps the line's dot; a phone's picture carries it.
        let avatar = Design::get().avatar;
        assert_eq!(
            avatar.header_line_dot(),
            [("desktop-header", true), ("phone-header", false)]
        );
        assert!(css().contains("--zirc-header-line-dot-desktop-header: inline-block;"));
        assert!(css().contains("--zirc-header-line-dot-phone-header: none;"));
    }

    #[test]
    fn a_step_reads_its_phone_size_where_it_differs() {
        // The phone scale (the user's choice, 3 Dec 2026).
        let text = &Design::get().text;
        assert_eq!(
            (
                text.secondary.on_phone().size,
                text.secondary.on_phone().line
            ),
            (14, 20)
        );
        assert_eq!(text.caption.on_phone(), text.caption);
    }

    #[test]
    fn buttons_name_colours_and_a_radius_that_exist() {
        let roles: Vec<&str> = Theme::dark()
            .roles()
            .iter()
            .map(|(name, _)| *name)
            .collect();
        for (name, style) in Design::get().button.styles.all() {
            for role in [
                style.ground.as_ref(),
                Some(&style.text),
                style.border.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                assert!(
                    roles.contains(&role.as_str()),
                    "{name} button: no role {role}"
                );
            }
        }
        let radii: Vec<&str> = Design::get().radius.all().iter().map(|(n, _)| *n).collect();
        assert!(radii.contains(&Design::get().button.radius.as_str()));
    }

    #[test]
    fn the_new_surfaces_and_accents_read() {
        let mut failures = Vec::new();
        for theme in every_theme() {
            let surfaces = [
                "surface-ground",
                "surface-sidebar",
                "surface-chat",
                "surface-raised",
                "card-ground",
                "surface-overlay",
            ];
            let pairs = ["text", "body", "muted", "signal"]
                .into_iter()
                .flat_map(|fg| surfaces.map(|bg| (fg, bg)))
                .chain([
                    ("text", "selected"),
                    ("signal", "selected"),
                    ("mention-chip-text", "mention-chip-ground"),
                    ("reaction-mine-text", "reaction-mine-ground"),
                    ("tonal-text", "tonal-ground"),
                    ("muted", "tag-ground"),
                    ("on-badge", "badge"),
                ]);
            for (fg, bg) in pairs {
                let ratio = role(theme, fg).contrast(role(theme, bg));
                if ratio < 4.5 {
                    failures.push(format!("{:?} {fg} on {bg}: {ratio:.2}", theme.mode));
                }
            }
        }
        assert!(failures.is_empty(), "below 4.5:1: {failures:?}");
    }

    #[test]
    fn presence_dots_show_on_the_lists() {
        // A dot is a graphic, so 3:1 against what it sits on, as WCAG asks of one.
        let mut failures = Vec::new();
        for theme in every_theme() {
            for dot in ["presence-here", "presence-away", "presence-busy"] {
                for bg in ["surface-sidebar", "surface-chat"] {
                    let ratio = role(theme, dot).contrast(role(theme, bg));
                    if ratio < 3.0 {
                        failures.push(format!("{:?} {dot} on {bg}: {ratio:.2}", theme.mode));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "below 3:1: {failures:?}");
    }

    #[test]
    fn white_reads_on_every_avatar() {
        // An avatar's picture or initials are white on its ground: 3:1, a graphic's, for every hue.
        let Avatar {
            saturation,
            lightness,
            ..
        } = *Avatar::get();
        let white = Rgb {
            r: 255,
            g: 255,
            b: 255,
        };
        let worst = (0..360u16)
            .map(|hue| {
                let ground = Rgb::hsl(f32::from(hue), saturation, lightness);
                (white.contrast(ground), hue)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((0.0, 0));
        assert!(worst.0 >= 3.0, "white on hue {}: {:.2}", worst.1, worst.0);
    }

    #[test]
    fn controls_edges_show() {
        // A control's boundary is a graphic too: 3:1 on whatever a control sits on.
        let mut failures = Vec::new();
        for theme in every_theme() {
            for bg in [
                "ground",
                "panel",
                "code-ground",
                "surface-raised",
                "card-ground",
            ] {
                let ratio = role(theme, "edge").contrast(role(theme, bg));
                if ratio < 3.0 {
                    failures.push(format!("{:?} edge on {bg}: {ratio:.2}", theme.mode));
                }
            }
        }
        assert!(failures.is_empty(), "below 3:1: {failures:?}");
    }

    /// Where every app draws text and marks: the window's grounds, its lists and sheets.
    const GROUNDS: [&str; 8] = [
        "ground",
        "panel",
        "surface-ground",
        "surface-sidebar",
        "surface-chat",
        "surface-raised",
        "card-ground",
        "surface-overlay",
    ];

    #[test]
    fn every_apps_words_read_at_aa() {
        // WCAG AA, as zirc.dev's Roles tab measures it (web/e2e/contrast.ts): 4.5:1 for
        // text, each role on each ground the apps draw it on, and on a selected row, a
        // mentioning row, code and a pill.
        let mut failures = Vec::new();
        for theme in every_theme() {
            let words = [
                "text",
                "body",
                "muted",
                "section-label",
                "faint",
                "signal",
                "channel",
                "ok",
                "warning",
                "error",
                "agent",
            ];
            let under = GROUNDS.into_iter().chain([
                "selected",
                "mention-ground",
                "code-ground",
                "pill-ground",
                "arrived-ground",
            ]);
            for bg in under {
                // "No messages yet" is muted on a selected row, where faint wouldn't read; a
                // section's label heads a part, on a ground, never on a row, code or a pill.
                for fg in words.into_iter().filter(|fg| {
                    !((*fg == "faint" && bg == "selected")
                        || (*fg == "section-label" && !GROUNDS.contains(&bg)))
                }) {
                    let ratio = role(theme, fg).contrast(role(theme, bg));
                    if ratio < 4.5 {
                        failures.push(format!("{:?} {fg} on {bg}: {ratio:.2}", theme.mode));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "below 4.5:1: {failures:?}");
    }

    #[test]
    fn every_name_reads_at_aa() {
        // A person's name in their colour, every hue, on every ground (not a selected row,
        // where it's in the text's colour).
        let mut failures = Vec::new();
        for theme in every_theme() {
            for bg in GROUNDS.into_iter().chain(["mention-ground"]) {
                let worst = (0..360u16)
                    .map(|hue| {
                        let name = Name::get().colour(theme.mode, f32::from(hue));
                        (name.contrast(role(theme, bg)), hue)
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .unwrap();
                if worst.0 < 4.5 {
                    failures.push(format!(
                        "{:?} hue {} on {bg}: {:.2}",
                        theme.mode, worst.1, worst.0
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "below 4.5:1: {failures:?}");
    }

    #[test]
    fn hsl_reads_as_css_does() {
        assert_eq!(Rgb::hsl(0.0, 1.0, 0.5).hex(), "#FF0000");
        assert_eq!(Rgb::hsl(120.0, 1.0, 0.25).hex(), "#008000");
        assert_eq!(Rgb::hsl(240.0, 0.5, 0.5).hex(), "#4040BF");
        assert_eq!(Rgb::hsl(360.0, 0.0, 1.0).hex(), "#FFFFFF");
    }

    #[test]
    fn every_apps_marks_show_at_aa() {
        // A mark that says something (a control's edge, a mentioning row's edge, the edge of
        // a reaction of ours, a count's pill): 3:1 on every ground, as WCAG asks of a graphic.
        let mut failures = Vec::new();
        for theme in every_theme() {
            // Not inside a field (surface-ground), whose edge is drawn against what's around it.
            for bg in GROUNDS.into_iter().filter(|bg| *bg != "surface-ground") {
                for mark in ["edge", "mention-edge", "reaction-mine-border", "badge"] {
                    let ratio = role(theme, mark).contrast(role(theme, bg));
                    if ratio < 3.0 {
                        failures.push(format!("{:?} {mark} on {bg}: {ratio:.2}", theme.mode));
                    }
                }
            }
            // Presence's dots, on a selected row too, where a conversation's face is: here
            // was 2.75:1 there in light. Not gone's hollow ring, which is drawn to recede.
            for bg in GROUNDS.into_iter().chain(["selected"]) {
                for mark in ["presence-here", "presence-away", "presence-busy"] {
                    let ratio = role(theme, mark).contrast(role(theme, bg));
                    if ratio < 3.0 {
                        failures.push(format!("{:?} {mark} on {bg}: {ratio:.2}", theme.mode));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "below 3:1: {failures:?}");
    }

    #[test]
    fn reads_the_logo() {
        let logo = Logo::get();
        assert_eq!(logo.wordmark, "Zirc");
        assert!((logo.icon_mark_side - 0.7).abs() < f32::EPSILON);
        assert_eq!(logo.tile.set.hex(), "#FFFFFF");
        assert_eq!(Tile::colour(), Theme::light().signal_fill);
        assert_eq!(Tile::colour().hex(), "#0073E6");
    }

    /// The braid is four strands in eight pieces that leave each other room, inside the box,
    /// and inside the tile, clear of its rounded corners.
    #[test]
    fn braids_a_hash_that_fits() {
        let logo = Logo::get();
        let strands = logo.tile.strands;
        let pieces = strands.pieces();
        assert_eq!(pieces.iter().filter(|piece| piece.down).count(), 4);
        assert_eq!(pieces.iter().filter(|piece| !piece.down).count(), 4);
        // An upper piece across ends a gap short of the strand that passes over it.
        let (across, over) = (pieces[0].points, pieces[1].points);
        assert!(over[0].0 - across[1].0 > strands.stroke + strands.gap);
        let (left, top, right, bottom) = strands.bounds();
        assert!(left >= 0.0 && top >= 0.0 && right <= Logo::BOX && bottom <= Logo::BOX);
        let tile = &logo.tile;
        // A margin of a strand's width all round, corners and all.
        let margin = tile.strands.stroke;
        for piece in tile.strands.pieces() {
            for point in piece.points {
                assert!(
                    tile.holds(point, margin),
                    "{point:?} outside the tile's margin"
                );
            }
        }
        let middle = Logo::BOX / 2.0;
        assert!(tile.holds((middle, middle), 0.0));
        let corner = middle - tile.side / 2.0 + 1.0;
        assert!(
            !tile.holds((corner, corner), 0.0),
            "a corner is rounded off"
        );
    }

    #[test]
    fn holds_androids_res_files() {
        let file = |path: &str| {
            android::RES
                .iter()
                .find(|(p, _)| *p == path)
                .unwrap_or_else(|| panic!("no {path}"))
                .1
        };
        for density in ["mdpi", "hdpi", "xhdpi", "xxhdpi", "xxxhdpi"] {
            for layer in ["foreground", "background", "monochrome"] {
                let png = file(&format!("mipmap-{density}/ic_launcher_{layer}.png"));
                assert_eq!(&png[1..4], b"PNG");
            }
        }
        let launcher = String::from_utf8_lossy(file("mipmap-anydpi-v26/ic_launcher.xml"));
        assert!(launcher.contains("<monochrome"));
        for vector in [
            "drawable/ic_notification.xml",
            "drawable/zirc_wordmark.xml",
            "drawable-night/zirc_wordmark.xml",
        ] {
            assert!(String::from_utf8_lossy(file(vector)).contains("<vector"));
        }
        // The light wordmark by day, the dark by night.
        let day = String::from_utf8_lossy(file("drawable/zirc_wordmark.xml"));
        assert!(day.contains(&Theme::of(Mode::Light).text.hex()));
        let night = String::from_utf8_lossy(file("drawable-night/zirc_wordmark.xml"));
        assert!(night.contains(&Theme::of(Mode::Dark).text.hex()));
    }

    #[test]
    fn ships_the_fonts() {
        // TrueType files start with version 1.0.
        assert_eq!(&fonts::MONO[..4], &[0, 1, 0, 0]);
        assert_eq!(&fonts::MONO_ITALIC[..4], &[0, 1, 0, 0]);
        assert!(fonts::LICENCE.contains("SIL Open Font License"));
        for file in fonts::UI_STATIC {
            assert_eq!(&file[..4], &[0, 1, 0, 0]);
        }
        assert!(fonts::UI_LICENCE.contains("SIL Open Font License"));
        assert!(fonts::UI_LICENCE.contains("Inter"));
    }
}

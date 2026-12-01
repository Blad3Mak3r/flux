//! Generators: clips of the VJ grid whose picture Xhape makes itself instead of reading a video, such
//! as a solid colour or a strobe. A generator fills the composition, and its parameters are stored
//! with the clip; a parameter missing from a file takes its default, so a new clip is named by its
//! kind alone.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::serde_util::full;
use crate::{ProjectError, Result};

/// Fastest a strobe flashes or a noise changes, a second.
pub const MAX_RATE: f32 = 30.0;
/// The size of a text block, as fractions of the composition's height.
const TEXT_SIZE: (f32, f32) = (0.01, 2.0);
/// How far the centre of a text block can be, as fractions of the composition.
const TEXT_POSITION: (f32, f32) = (-1.0, 2.0);
/// The tracking and leading of a text block, in ems.
const TEXT_SPACE: (f32, f32) = (-0.5, 2.0);
/// The width of an outline's line, in composition pixels.
const OUTLINE_WIDTH: (f32, f32) = (1.0, 200.0);
/// The widest an outline's corner radius is, in composition pixels.
const OUTLINE_RADIUS: f32 = 500.0;

/// The beats a chaser takes for a step.
const CHASER_BEATS: (f32, f32) = (0.0625, 16.0);
/// The most echoes a chaser leaves behind.
const CHASER_ECHOES: f32 = 8.0;

/// The size asked of a live input's device.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiveSize {
    /// Whatever the device opens with.
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "1280x720")]
    P720,
    #[serde(rename = "1920x1080")]
    P1080,
    #[serde(rename = "3840x2160")]
    P2160,
}

impl LiveSize {
    /// Width and height in pixels, `None` for `auto`.
    pub fn pixels(self) -> Option<(u32, u32)> {
        match self {
            Self::Auto => None,
            Self::P720 => Some((1280, 720)),
            Self::P1080 => Some((1920, 1080)),
            Self::P2160 => Some((3840, 2160)),
        }
    }
}

/// The frame rate asked of a live input's device.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LiveRate {
    /// Whatever the device opens with.
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "25")]
    F25,
    #[serde(rename = "30")]
    F30,
    #[serde(rename = "50")]
    F50,
    #[serde(rename = "59.94")]
    F59_94,
    #[serde(rename = "60")]
    F60,
}

impl LiveRate {
    /// The rate as FFmpeg's `framerate` option writes it, `None` for `auto`.
    pub fn option(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::F25 => Some("25"),
            Self::F30 => Some("30"),
            Self::F50 => Some("50"),
            Self::F59_94 => Some("59.94"),
            Self::F60 => Some("60"),
        }
    }
}

/// The numbers of a generator that a modulation can move: its name, its range and the step a
/// modulated value is rounded to. Rounding keeps a text block's picture the same while the value
/// moves less than a step, which saves drawing it again; a step is about a pixel of the picture.
pub const NUMBERS: [(&str, f32, f32, f32); 19] = [
    ("rate", 0.01, MAX_RATE, 0.01),
    ("width", 0.01, 1.0, 0.01),
    ("angle", -360.0, 360.0, 0.1),
    ("size", TEXT_SIZE.0, TEXT_SIZE.1, 0.001),
    ("opacity", 0.0, 1.0, 1.0 / 255.0),
    ("positionX", TEXT_POSITION.0, TEXT_POSITION.1, 0.0005),
    ("positionY", TEXT_POSITION.0, TEXT_POSITION.1, 0.001),
    ("rotation", -360.0, 360.0, 0.1),
    ("tracking", TEXT_SPACE.0, TEXT_SPACE.1, 0.002),
    ("leading", TEXT_SPACE.0, TEXT_SPACE.1, 0.002),
    ("lineWidth", OUTLINE_WIDTH.0, OUTLINE_WIDTH.1, 0.1),
    ("radius", 0.0, OUTLINE_RADIUS, 0.5),
    ("fill", 0.0, 1.0, 1.0 / 255.0),
    ("length", 0.0, 1.0, 0.001),
    ("offset", 0.0, 1.0, 0.001),
    ("beats", CHASER_BEATS.0, CHASER_BEATS.1, 0.01),
    ("flash", 0.01, 1.0, 0.01),
    ("fade", 0.0, 1.0, 0.01),
    ("echoes", 0.0, CHASER_ECHOES, 1.0),
];

/// The range of the generator number `name`, whichever generator has it.
pub fn number_range(name: &str) -> Option<(f32, f32)> {
    NUMBERS
        .iter()
        .find(|n| n.0 == name)
        .map(|&(_, lo, hi, _)| (lo, hi))
}

/// Most characters a text block holds.
pub const MAX_TEXT: usize = 4000;
/// Longest a font family or style name is.
const MAX_NAME: usize = 128;
/// What a text block's advance can be, in beats; 0 is by hand.
pub const ADVANCES: [u32; 6] = [0, 1, 2, 4, 8, 16];

/// How the lines of a text block sit against each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextAlign {
    Left,
    #[default]
    Center,
    Right,
}

/// Whether a text block shows all its lines or one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextLines {
    #[default]
    All,
    One,
}

/// Where an outline's line sits against the edge of its slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutlinePosition {
    #[default]
    Inside,
    Center,
    Outside,
}

/// The order a chaser visits its slices in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChaserPattern {
    #[default]
    Forward,
    Backward,
    PingPong,
    Random,
    OddEven,
    All,
}

/// How a chaser numbers its slices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChaserOrder {
    /// The Advanced Output's: by screen, then slice.
    #[default]
    List,
    LeftToRight,
    TopToBottom,
}

/// What a generator draws, with its parameters. Colours are `#rrggbb`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Generator {
    /// One colour over the whole composition.
    Solid {
        #[serde(default = "white")]
        colour: String,
    },
    /// Flashes of `colour`, `rate` a second, each lasting `width` of the time between two (0 to 1);
    /// between flashes what is below shows.
    Strobe {
        #[serde(default = "white")]
        colour: String,
        #[serde(default = "strobe_rate")]
        rate: f32,
        #[serde(default = "half")]
        width: f32,
    },
    /// From `from` to `to` across the composition, along `angle` degrees: 0 is left to right, 90
    /// top to bottom.
    Gradient {
        #[serde(default = "black")]
        from: String,
        #[serde(default = "white")]
        to: String,
        #[serde(default)]
        angle: f32,
    },
    /// The colour bars of a video test card.
    Bars,
    /// A generator patch from this show's graph library or the bundled presets. `values` holds
    /// this clip's own value of each input the graph exposes, by [`crate::graph::ExposedInput::key`];
    /// an input it lacks takes the graph's default.
    Graph {
        patch: String,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        values: BTreeMap<String, f32>,
    },
    /// Random snow of `colour`, new `rate` times a second.
    Noise {
        #[serde(default = "white")]
        colour: String,
        #[serde(default = "noise_rate")]
        rate: f32,
    },
    /// The picture of a camera or capture card, by the name the system gives it; black while there
    /// is none (no `device` yet, or it is not connected). It is stored by name, never by position.
    LiveInput {
        #[serde(default)]
        device: String,
        /// The picture size asked of the device; a device that lacks it is opened as `auto`.
        #[serde(default)]
        size: LiveSize,
        /// The frame rate asked of the device; a device that lacks it is opened as `auto`.
        #[serde(default)]
        rate: LiveRate,
    },
    /// A block of text over a transparent background, as Resolume's Text Block. `size` is the height
    /// of the font as a fraction of the composition's, `position_x` and `position_y` the centre of
    /// the block as fractions of its width and height, `rotation` degrees clockwise, `tracking` and
    /// `leading` extra space between glyphs and between lines in ems. With `lines` `one`, `line` is
    /// the line shown and `advance` steps it to the next every that many beats (0 is by hand), so
    /// the line shown goes round the lines that are not empty.
    #[serde(rename_all = "camelCase")]
    Text {
        #[serde(default = "text")]
        text: String,
        #[serde(default = "font")]
        font: String,
        #[serde(default = "style")]
        style: String,
        #[serde(default = "text_size")]
        size: f32,
        #[serde(default = "white")]
        colour: String,
        #[serde(default = "full")]
        opacity: f32,
        #[serde(default)]
        align: TextAlign,
        #[serde(default = "half")]
        position_x: f32,
        #[serde(default = "half")]
        position_y: f32,
        #[serde(default)]
        rotation: f32,
        #[serde(default)]
        tracking: f32,
        #[serde(default)]
        leading: f32,
        #[serde(default)]
        lines: TextLines,
        #[serde(default)]
        line: u32,
        #[serde(default)]
        advance: u32,
    },
    /// The outline of the slices of the Advanced Output, over a transparent background, as
    /// Resolume's Slice Outline and Slice Snake. It is drawn at each slice's input, the part of the
    /// composition the slice takes, so the line lands on the slice's edges at the output. `slices`
    /// are the ids to outline, all the visible ones when empty. `line_width` and `radius` are in
    /// composition pixels, `fill` the opacity of the slice's inside, `length` the fraction of each
    /// perimeter drawn and `offset` where along it the drawn part starts, clockwise from the top
    /// left corner.
    #[serde(rename_all = "camelCase")]
    Outline {
        #[serde(default = "white")]
        colour: String,
        #[serde(default = "outline_width")]
        line_width: f32,
        #[serde(default)]
        radius: f32,
        #[serde(default)]
        fill: f32,
        #[serde(default = "full")]
        length: f32,
        #[serde(default)]
        offset: f32,
        #[serde(default)]
        position: OutlinePosition,
        #[serde(default)]
        slices: Vec<String>,
    },
    /// A beat-synced strobe that runs across the slices of the Advanced Output, as Hybrid
    /// Constructs' Chaser: each step lights one slice at its input, filled with `colour`, over a
    /// transparent background. A step takes `beats` of the grid's clock (the beats since the grid
    /// started counting, as a text block's lines step on); the slice is lit at full for the first
    /// `flash` of the step, then fades out over `fade` of it. `echoes` previous steps stay lit,
    /// each dimmer. `slices` are the ids chased, all the visible ones when empty.
    #[serde(rename_all = "camelCase")]
    Chaser {
        #[serde(default = "white")]
        colour: String,
        #[serde(default = "full")]
        beats: f32,
        #[serde(default = "half")]
        flash: f32,
        #[serde(default)]
        fade: f32,
        #[serde(default)]
        echoes: f32,
        #[serde(default)]
        pattern: ChaserPattern,
        #[serde(default)]
        order: ChaserOrder,
        #[serde(default)]
        slices: Vec<String>,
    },
}

fn outline_width() -> f32 {
    4.0
}

fn white() -> String {
    "#ffffff".into()
}

fn black() -> String {
    "#000000".into()
}

fn strobe_rate() -> f32 {
    8.0
}

fn noise_rate() -> f32 {
    MAX_RATE
}

fn half() -> f32 {
    0.5
}

fn text() -> String {
    "Text".into()
}

fn font() -> String {
    "Inter".into()
}

fn style() -> String {
    "Bold".into()
}

fn text_size() -> f32 {
    0.12
}

impl Generator {
    /// Whether it has no length: a live input shows its device for as long as the clip plays, so
    /// no duration, end action, countdown or transport applies to it.
    pub fn is_endless(&self) -> bool {
        matches!(self, Self::LiveInput { .. })
    }

    /// The names of its numbers a modulation can move.
    pub fn numbers(&self) -> &'static [&'static str] {
        match self {
            Self::Strobe { .. } => &["rate", "width"],
            Self::Noise { .. } => &["rate"],
            Self::Gradient { .. } => &["angle"],
            Self::Text { .. } => &[
                "size",
                "opacity",
                "positionX",
                "positionY",
                "rotation",
                "tracking",
                "leading",
            ],
            Self::Outline { .. } => &["lineWidth", "radius", "fill", "length", "offset"],
            Self::Chaser { .. } => &["beats", "flash", "fade", "echoes"],
            Self::Solid { .. } | Self::Bars | Self::LiveInput { .. } | Self::Graph { .. } => &[],
        }
    }

    fn number_mut(&mut self, name: &str) -> Option<&mut f32> {
        match (self, name) {
            (Self::Strobe { rate, .. } | Self::Noise { rate, .. }, "rate") => Some(rate),
            (Self::Strobe { width, .. }, "width") => Some(width),
            (Self::Gradient { angle, .. }, "angle") => Some(angle),
            (Self::Text { size, .. }, "size") => Some(size),
            (Self::Text { opacity, .. }, "opacity") => Some(opacity),
            (Self::Text { position_x, .. }, "positionX") => Some(position_x),
            (Self::Text { position_y, .. }, "positionY") => Some(position_y),
            (Self::Text { rotation, .. }, "rotation") => Some(rotation),
            (Self::Text { tracking, .. }, "tracking") => Some(tracking),
            (Self::Text { leading, .. }, "leading") => Some(leading),
            (Self::Outline { line_width, .. }, "lineWidth") => Some(line_width),
            (Self::Outline { radius, .. }, "radius") => Some(radius),
            (Self::Outline { fill, .. }, "fill") => Some(fill),
            (Self::Outline { length, .. }, "length") => Some(length),
            (Self::Outline { offset, .. }, "offset") => Some(offset),
            (Self::Chaser { beats, .. }, "beats") => Some(beats),
            (Self::Chaser { flash, .. }, "flash") => Some(flash),
            (Self::Chaser { fade, .. }, "fade") => Some(fade),
            (Self::Chaser { echoes, .. }, "echoes") => Some(echoes),
            _ => None,
        }
    }

    /// The graph control `name` of this generator in `graphs`, if it is a graph that exposes it.
    pub fn graph_control<'a>(
        &self,
        graphs: &'a crate::graph::Library,
        name: &str,
    ) -> Option<&'a crate::graph::ExposedInput> {
        match self {
            Self::Graph { patch, .. } => graphs.control(patch, name),
            _ => None,
        }
    }

    /// Sets the number `name` to a modulated `value`, rounded to its step and kept in its range;
    /// nothing when this generator has no such number.
    pub fn set_modulated(&mut self, name: &str, value: f32) {
        // A graph's control is kept into its range when it is drawn, which knows the graph.
        if let Self::Graph { values, .. } = self {
            values.insert(name.to_owned(), value);
            return;
        }
        let Some(&(_, lo, hi, step)) = NUMBERS.iter().find(|n| n.0 == name) else {
            return;
        };
        if let Some(number) = self.number_mut(name) {
            *number = ((value / step).round() * step).clamp(lo, hi);
        }
    }

    /// Its colours, to check.
    fn colours(&self) -> Vec<&str> {
        match self {
            Self::Solid { colour }
            | Self::Strobe { colour, .. }
            | Self::Noise { colour, .. }
            | Self::Text { colour, .. }
            | Self::Outline { colour, .. }
            | Self::Chaser { colour, .. } => vec![colour],
            Self::Gradient { from, to, .. } => vec![from, to],
            Self::Bars | Self::LiveInput { .. } | Self::Graph { .. } => Vec::new(),
        }
    }

    /// Itself with each number brought into its range, as a fader stands; a number that is not one
    /// stays, for [`Generator::validate`] to refuse.
    pub(crate) fn tidy(mut self) -> Self {
        let into = |v: &mut f32, min: f32, max: f32| *v = v.clamp(min, max);
        // The smallest rate and width that still flash.
        const LEAST: f32 = 0.01;
        match &mut self {
            Self::Strobe { rate, width, .. } => {
                into(rate, LEAST, MAX_RATE);
                into(width, LEAST, 1.0);
            }
            Self::Noise { rate, .. } => into(rate, LEAST, MAX_RATE),
            Self::Gradient { angle, .. } => into(angle, -360.0, 360.0),
            Self::Text {
                text,
                size,
                opacity,
                position_x,
                position_y,
                rotation,
                tracking,
                leading,
                advance,
                ..
            } => {
                // Lines end in `\n`, a tab is a space, and no other control character is text.
                *text = text
                    .replace("\r\n", "\n")
                    .chars()
                    .filter_map(|c| match c {
                        '\r' => Some('\n'),
                        '\t' => Some(' '),
                        c if c.is_control() && c != '\n' => None,
                        c => Some(c),
                    })
                    .collect();
                into(size, TEXT_SIZE.0, TEXT_SIZE.1);
                into(opacity, 0.0, 1.0);
                into(position_x, TEXT_POSITION.0, TEXT_POSITION.1);
                into(position_y, TEXT_POSITION.0, TEXT_POSITION.1);
                into(rotation, -360.0, 360.0);
                into(tracking, TEXT_SPACE.0, TEXT_SPACE.1);
                into(leading, TEXT_SPACE.0, TEXT_SPACE.1);
                // The nearest step that exists.
                if let Some(&nearest) = ADVANCES.iter().min_by_key(|a| a.abs_diff(*advance)) {
                    *advance = nearest;
                }
            }
            Self::Outline {
                line_width,
                radius,
                fill,
                length,
                offset,
                ..
            } => {
                into(line_width, OUTLINE_WIDTH.0, OUTLINE_WIDTH.1);
                into(radius, 0.0, OUTLINE_RADIUS);
                into(fill, 0.0, 1.0);
                into(length, 0.0, 1.0);
                into(offset, 0.0, 1.0);
            }
            Self::Chaser {
                beats,
                flash,
                fade,
                echoes,
                ..
            } => {
                into(beats, CHASER_BEATS.0, CHASER_BEATS.1);
                into(flash, LEAST, 1.0);
                into(fade, 0.0, 1.0);
                *echoes = echoes.round().clamp(0.0, CHASER_ECHOES);
            }
            Self::Solid { .. } | Self::Bars | Self::LiveInput { .. } | Self::Graph { .. } => {}
        }
        self
    }

    /// Checks its parameters: known colours, a rate above 0 up to [`MAX_RATE`], a flash width
    /// above 0 up to 1, an angle of -360 to 360 and a text block's text and numbers.
    pub(crate) fn validate(&self) -> Result<()> {
        if let Self::Graph { patch, values } = self
            && (!crate::graph::valid_text(patch)
                || values.len() > crate::graph::MAX_EXPOSED_INPUTS
                || values
                    .iter()
                    .any(|(key, value)| !crate::graph::valid_text(key) || !value.is_finite()))
        {
            return Err(crate::graph::invalid("invalid generator graph"));
        }
        if let Some(bad) = self.colours().into_iter().find(|c| rgb(c).is_none()) {
            return Err(ProjectError::Invalid(format!(
                "a generator colour must look like #rrggbb: {bad}"
            )));
        }
        if let Self::LiveInput { device, .. } = self
            && (device.chars().count() > MAX_NAME || device.chars().any(char::is_control))
        {
            return Err(ProjectError::Invalid(
                "a live input's device name is too long or holds control characters".into(),
            ));
        }
        if let Self::Text {
            text, font, style, ..
        } = self
        {
            if text.chars().count() > MAX_TEXT {
                return Err(ProjectError::Invalid(format!(
                    "a text block holds at most {MAX_TEXT} characters"
                )));
            }
            let bad =
                |name: &str| name.chars().count() > MAX_NAME || name.chars().any(char::is_control);
            if text.chars().any(|c| c.is_control() && c != '\n') || bad(font) || bad(style) {
                return Err(ProjectError::Invalid(
                    "a text block's text and font cannot hold control characters".into(),
                ));
            }
        }
        let fine = match *self {
            Self::Strobe { rate, width, .. } => {
                rate > 0.0 && rate <= MAX_RATE && width > 0.0 && width <= 1.0
            }
            Self::Noise { rate, .. } => rate > 0.0 && rate <= MAX_RATE,
            Self::Gradient { angle, .. } => (-360.0..=360.0).contains(&angle),
            Self::Text {
                size,
                opacity,
                position_x,
                position_y,
                rotation,
                tracking,
                leading,
                advance,
                ..
            } => {
                TEXT_SIZE.0 <= size
                    && size <= TEXT_SIZE.1
                    && (0.0..=1.0).contains(&opacity)
                    && [position_x, position_y]
                        .iter()
                        .all(|p| (TEXT_POSITION.0..=TEXT_POSITION.1).contains(p))
                    && (-360.0..=360.0).contains(&rotation)
                    && [tracking, leading]
                        .iter()
                        .all(|s| (TEXT_SPACE.0..=TEXT_SPACE.1).contains(s))
                    && ADVANCES.contains(&advance)
            }
            Self::Outline {
                line_width,
                radius,
                fill,
                length,
                offset,
                ..
            } => {
                (OUTLINE_WIDTH.0..=OUTLINE_WIDTH.1).contains(&line_width)
                    && (0.0..=OUTLINE_RADIUS).contains(&radius)
                    && [fill, length, offset]
                        .iter()
                        .all(|n| (0.0..=1.0).contains(n))
            }
            Self::Chaser {
                beats,
                flash,
                fade,
                echoes,
                ..
            } => {
                (CHASER_BEATS.0..=CHASER_BEATS.1).contains(&beats)
                    && (0.01..=1.0).contains(&flash)
                    && (0.0..=1.0).contains(&fade)
                    && echoes.fract() == 0.0
                    && (0.0..=CHASER_ECHOES).contains(&echoes)
            }
            Self::Solid { .. } | Self::Bars | Self::LiveInput { .. } | Self::Graph { .. } => true,
        };
        if fine {
            Ok(())
        } else {
            Err(ProjectError::Invalid(format!(
                "a generator needs a rate of 0 to {MAX_RATE}, a width of 0 to 1, an angle of -360 to 360, and a text block a size of {} to {}, an opacity of 0 to 1, a position of {} to {}, spacing of {} to {} and an advance of 0, 1, 2, 4, 8 or 16 beats, and an outline a line width of 1 to 200, a radius of 0 to 500, and a fill, length and offset of 0 to 1, and a chaser beats of 0.0625 to 16, a flash of 0.01 to 1, a fade of 0 to 1 and 0 to 8 echoes",
                TEXT_SIZE.0,
                TEXT_SIZE.1,
                TEXT_POSITION.0,
                TEXT_POSITION.1,
                TEXT_SPACE.0,
                TEXT_SPACE.1
            )))
        }
    }
}

impl Generator {
    /// What a text block draws `beats` into the grid's clock: all its text, or the one line its
    /// `line` and `advance` pick; `None` for another generator and when there is nothing to show.
    pub fn shown_text(&self, beats: f64) -> Option<String> {
        let Self::Text { text, lines, .. } = self else {
            return None;
        };
        if text.trim().is_empty() {
            return None;
        }
        match lines {
            TextLines::All => Some(text.clone()),
            TextLines::One => text
                .split('\n')
                .nth(self.shown_line(beats)?)
                .map(str::to_owned),
        }
    }
}

impl Generator {
    /// The line of its text a text block shows `beats` into the grid's clock, as an index into
    /// the lines split by `\n`; `None` unless it shows one line at a time and has one to show.
    pub fn shown_line(&self, beats: f64) -> Option<usize> {
        let Self::Text {
            text,
            lines: TextLines::One,
            line,
            advance,
            ..
        } = self
        else {
            return None;
        };
        let steps = if *advance == 0 || beats.is_nan() || beats <= 0.0 {
            0
        } else {
            (beats / f64::from(*advance)).floor() as u64
        };
        shown_line(text, *line, steps)
    }
}

/// The indices of the lines of `text` that are not empty.
fn filled(text: &str) -> Vec<usize> {
    text.split('\n')
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(i, _)| i)
        .collect()
}

/// Where `line` stands among the filled ones: itself, or the next one after it, wrapping.
fn place(filled: &[usize], line: u32) -> usize {
    filled.iter().position(|&i| i >= line as usize).unwrap_or(0)
}

/// The line of `text` shown `steps` lines after `line`, skipping the empty ones and wrapping round;
/// `None` when every line is empty.
pub fn shown_line(text: &str, line: u32, steps: u64) -> Option<usize> {
    let filled = filled(text);
    let len = filled.len() as u64;
    (len > 0).then(|| filled[((place(&filled, line) as u64 + steps % len) % len) as usize])
}

/// `line` moved `by` lines (backwards when negative), skipping the empty ones and wrapping round;
/// `line` itself when every line is empty.
pub fn step_line(text: &str, line: u32, by: i32) -> u32 {
    let filled = filled(text);
    let Some(len) = i64::try_from(filled.len()).ok().filter(|&n| n > 0) else {
        return line;
    };
    let to = (place(&filled, line) as i64 + i64::from(by)).rem_euclid(len);
    filled[to as usize] as u32
}

/// The red, green and blue of `#rrggbb`.
pub fn rgb(colour: &str) -> Option<[u8; 3]> {
    let digits = colour.strip_prefix('#')?;
    if digits.len() != 6 || !digits.is_ascii() {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_input_is_stored_by_device_name() {
        let live: Generator = serde_json::from_str(r#"{"kind":"liveInput"}"#).unwrap();
        assert_eq!(
            live,
            Generator::LiveInput {
                device: String::new(),
                size: LiveSize::Auto,
                rate: LiveRate::Auto
            }
        );
        let asked: Generator = serde_json::from_str(
            r#"{"kind":"liveInput","device":"x","size":"1920x1080","rate":"59.94"}"#,
        )
        .unwrap();
        assert_eq!(
            asked,
            Generator::LiveInput {
                device: "x".into(),
                size: LiveSize::P1080,
                rate: LiveRate::F59_94
            }
        );
        assert_eq!(serde_json::to_value(&asked).unwrap()["rate"], "59.94");
        for bad in [r#""size":"640x480""#, r#""rate":"24""#] {
            let text = format!(r#"{{"kind":"liveInput",{bad}}}"#);
            assert!(serde_json::from_str::<Generator>(&text).is_err(), "{bad}");
        }
        let named: Generator =
            serde_json::from_str(r#"{"kind":"liveInput","device":"/dev/video0"}"#).unwrap();
        assert!(named.validate().is_ok());
        assert!(named.numbers().is_empty());
        let bad = Generator::LiveInput {
            device: "a\nb".into(),
            size: LiveSize::Auto,
            rate: LiveRate::Auto,
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn a_kind_alone_should_read_with_the_default_parameters() {
        let strobe: Generator = serde_json::from_str(r#"{"kind":"strobe"}"#).unwrap();
        assert_eq!(
            strobe,
            Generator::Strobe {
                colour: "#ffffff".into(),
                rate: 8.0,
                width: 0.5
            }
        );
        assert!(strobe.validate().is_ok());
        let bars: Generator = serde_json::from_str(r#"{"kind":"bars"}"#).unwrap();
        assert_eq!(bars, Generator::Bars);
    }

    #[test]
    fn validate_should_refuse_bad_colours_and_rates() {
        let colour = Generator::Solid {
            colour: "red".into(),
        };
        assert!(colour.validate().is_err());
        for rate in [0.0, MAX_RATE + 1.0, f32::NAN] {
            let noise = Generator::Noise {
                colour: "#ffffff".into(),
                rate,
            };
            assert!(noise.validate().is_err(), "{rate}");
        }
    }

    #[test]
    fn tidy_should_bring_numbers_into_range() {
        let fast = Generator::Strobe {
            colour: "#ffffff".into(),
            rate: 100.0,
            width: -1.0,
        };
        assert!(fast.clone().tidy().validate().is_ok());
        let nan = Generator::Gradient {
            from: "#000000".into(),
            to: "#ffffff".into(),
            angle: f32::NAN,
        };
        assert!(nan.tidy().validate().is_err());
    }

    fn text(text: &str) -> Generator {
        serde_json::from_value(serde_json::json!({ "kind": "text", "text": text })).unwrap()
    }

    #[test]
    fn a_text_block_should_read_with_its_defaults_and_round_trip() {
        let block: Generator = serde_json::from_str(r#"{"kind":"text"}"#).unwrap();
        assert_eq!(
            block,
            Generator::Text {
                text: "Text".into(),
                font: "Inter".into(),
                style: "Bold".into(),
                size: 0.12,
                colour: "#ffffff".into(),
                opacity: 1.0,
                align: TextAlign::Center,
                position_x: 0.5,
                position_y: 0.5,
                rotation: 0.0,
                tracking: 0.0,
                leading: 0.0,
                lines: TextLines::All,
                line: 0,
                advance: 0,
            }
        );
        assert!(block.validate().is_ok());
        let json = serde_json::to_value(&block).unwrap();
        assert_eq!(json["positionX"], 0.5);
        assert_eq!(json["align"], "center");
        assert_eq!(serde_json::from_value::<Generator>(json).unwrap(), block);
    }

    #[test]
    fn validate_should_refuse_a_long_text_and_numbers_out_of_range() {
        assert!(text(&"a".repeat(MAX_TEXT)).validate().is_ok());
        assert!(text(&"a".repeat(MAX_TEXT + 1)).validate().is_err());
        assert!(text("a\u{7}b").validate().is_err());
        let bad = |field: &str, value: serde_json::Value| {
            let mut json = serde_json::json!({ "kind": "text" });
            json[field] = value;
            serde_json::from_value::<Generator>(json)
                .unwrap()
                .validate()
        };
        assert!(bad("size", 0.0.into()).is_err());
        assert!(bad("opacity", 1.5.into()).is_err());
        assert!(bad("advance", 3.into()).is_err());
        assert!(bad("positionX", 9.0.into()).is_err());
        assert!(bad("font", "x".repeat(200).into()).is_err());
        assert!(bad("size", 0.5.into()).is_ok());
    }

    #[test]
    fn tidy_should_clean_a_text_and_bring_its_numbers_in() {
        let Generator::Text {
            text,
            size,
            advance,
            ..
        } = serde_json::from_value::<Generator>(serde_json::json!({
            "kind": "text", "text": "a\r\nb\tc\u{7}", "size": 9.0, "advance": 5
        }))
        .unwrap()
        .tidy()
        else {
            unreachable!()
        };
        assert_eq!((text.as_str(), size, advance), ("a\nb c", 2.0, 4));
    }

    #[test]
    fn lines_should_step_by_hand_skipping_empty_ones_and_wrapping() {
        let text = "one\n\ntwo\n  \nthree";
        assert_eq!(step_line(text, 0, 1), 2);
        assert_eq!(step_line(text, 2, 1), 4);
        assert_eq!(step_line(text, 4, 1), 0, "wraps");
        assert_eq!(step_line(text, 0, -1), 4, "wraps back");
        assert_eq!(
            step_line(text, 1, 1),
            4,
            "from an empty line, the next one is two's successor"
        );
        assert_eq!(step_line("\n\n", 1, 1), 1, "nothing to step to");
    }

    #[test]
    fn a_single_line_should_follow_the_beats_by_its_advance() {
        let block = |advance: u32, line: u32| {
            serde_json::from_value::<Generator>(serde_json::json!({
                "kind": "text", "text": "a\n\nb\nc", "lines": "one", "line": line, "advance": advance
            }))
            .unwrap()
        };
        let shown = |g: &Generator, beats: f64| g.shown_text(beats).unwrap();
        let manual = block(0, 2);
        assert_eq!(
            (shown(&manual, 0.0), shown(&manual, 99.0)),
            ("b".into(), "b".into())
        );
        let every_two = block(2, 0);
        let seen: Vec<String> = [0.0, 1.9, 2.0, 4.0, 6.0, 8.0]
            .map(|b| shown(&every_two, b))
            .into();
        assert_eq!(
            seen,
            ["a", "a", "b", "c", "a", "b"],
            "steps, skipping the empty line, wrapping"
        );
        assert_eq!(shown(&block(1, 3), 1.0), "a", "from the last line it wraps");
        assert_eq!(shown(&block(1, 0), -4.0), "a", "no beats before the start");
        assert_eq!(text("   ").shown_text(0.0), None);
        assert_eq!(
            text("x\ny").shown_text(0.0).as_deref(),
            Some("x\ny"),
            "all lines"
        );
    }

    #[test]
    fn shown_line_should_say_which_line_is_on_screen_only_for_one_line_at_a_time() {
        let block = |lines: &str| {
            serde_json::from_value::<Generator>(serde_json::json!({
                "kind": "text", "text": "a\n\nc", "lines": lines, "advance": 1
            }))
            .unwrap()
        };
        let one = block("one");
        assert_eq!(
            [0.0, 1.0, 2.0, 3.0].map(|b| one.shown_line(b)),
            [Some(0), Some(2), Some(0), Some(2)],
            "skips the empty line, wraps"
        );
        assert_eq!(block("all").shown_line(1.0), None);
        assert_eq!(Generator::Bars.shown_line(1.0), None);
    }

    #[test]
    fn modulated_numbers_should_be_rounded_to_their_step_and_kept_in_range() {
        let mut block = text("x");
        block.set_modulated("size", 0.123_456);
        block.set_modulated("rotation", 9999.0);
        block.set_modulated("rate", 3.0);
        let Generator::Text { size, rotation, .. } = block else {
            panic!("text");
        };
        assert!((size - 0.123).abs() < 1e-6, "{size}");
        assert_eq!(rotation, 360.0);
        // A text block has no rate, and every number has a range.
        assert!(!text("x").numbers().contains(&"rate"));
        for name in text("x").numbers() {
            assert!(number_range(name).is_some());
        }
    }

    #[test]
    fn an_outline_should_read_with_its_defaults_round_trip_and_be_checked() {
        let outline: Generator = serde_json::from_str(r#"{"kind":"outline"}"#).unwrap();
        assert_eq!(
            outline,
            Generator::Outline {
                colour: "#ffffff".into(),
                line_width: 4.0,
                radius: 0.0,
                fill: 0.0,
                length: 1.0,
                offset: 0.0,
                position: OutlinePosition::Inside,
                slices: Vec::new(),
            }
        );
        assert!(outline.validate().is_ok());
        let json = serde_json::to_value(&outline).unwrap();
        assert_eq!(json["lineWidth"], 4.0);
        assert_eq!(json["position"], "inside");
        assert_eq!(serde_json::from_value::<Generator>(json).unwrap(), outline);
        let bad = |field: &str, value: serde_json::Value| {
            let mut json = serde_json::json!({ "kind": "outline" });
            json[field] = value;
            serde_json::from_value::<Generator>(json)
                .unwrap()
                .validate()
        };
        assert!(bad("lineWidth", 0.5.into()).is_err());
        assert!(bad("lineWidth", 201.0.into()).is_err());
        assert!(bad("radius", 501.0.into()).is_err());
        assert!(bad("fill", 1.5.into()).is_err());
        assert!(bad("length", (-0.1).into()).is_err());
        assert!(bad("offset", 2.0.into()).is_err());
        assert!(bad("colour", "red".into()).is_err());
        assert!(bad("lineWidth", 200.0.into()).is_ok());
        let mut moved = outline.clone();
        moved.set_modulated("offset", 1.7);
        moved.set_modulated("lineWidth", 0.0);
        let Generator::Outline {
            offset, line_width, ..
        } = moved
        else {
            unreachable!()
        };
        assert_eq!((offset, line_width), (1.0, 1.0));
        for name in outline.numbers() {
            assert!(number_range(name).is_some(), "{name}");
        }
    }

    #[test]
    fn a_chaser_should_read_with_its_defaults_round_trip_and_be_checked() {
        let chaser: Generator = serde_json::from_str(r#"{"kind":"chaser"}"#).unwrap();
        assert_eq!(
            chaser,
            Generator::Chaser {
                colour: "#ffffff".into(),
                beats: 1.0,
                flash: 0.5,
                fade: 0.0,
                echoes: 0.0,
                pattern: ChaserPattern::Forward,
                order: ChaserOrder::List,
                slices: Vec::new(),
            }
        );
        assert!(chaser.validate().is_ok());
        let json = serde_json::to_value(&chaser).unwrap();
        assert_eq!(json["pattern"], "forward");
        assert_eq!(serde_json::from_value::<Generator>(json).unwrap(), chaser);
        let pong: Generator =
            serde_json::from_str(r#"{"kind":"chaser","pattern":"pingPong","order":"leftToRight"}"#)
                .unwrap();
        assert!(matches!(
            pong,
            Generator::Chaser {
                pattern: ChaserPattern::PingPong,
                order: ChaserOrder::LeftToRight,
                ..
            }
        ));
        let bad = |field: &str, value: serde_json::Value| {
            let mut json = serde_json::json!({ "kind": "chaser" });
            json[field] = value;
            serde_json::from_value::<Generator>(json)
                .unwrap()
                .validate()
        };
        assert!(bad("beats", 0.01.into()).is_err());
        assert!(bad("beats", 17.0.into()).is_err());
        assert!(bad("flash", 0.0.into()).is_err());
        assert!(bad("fade", 1.5.into()).is_err());
        assert!(bad("echoes", 9.0.into()).is_err());
        assert!(bad("echoes", 1.5.into()).is_err());
        assert!(bad("colour", "red".into()).is_err());
        assert!(bad("echoes", 8.0.into()).is_ok());
        let mut moved = chaser.clone();
        moved.set_modulated("echoes", 3.4);
        moved.set_modulated("beats", 99.0);
        let Generator::Chaser { echoes, beats, .. } = moved else {
            unreachable!()
        };
        assert_eq!((echoes, beats), (3.0, 16.0));
        for name in chaser.numbers() {
            assert!(number_range(name).is_some(), "{name}");
        }
    }

    #[test]
    fn rgb_should_read_a_hex_triplet() {
        assert_eq!(rgb("#ff8000"), Some([255, 128, 0]));
        assert_eq!(rgb("#ff80"), None);
        assert_eq!(rgb("ff8000"), None);
        assert_eq!(rgb("#ééé"), None);
    }
}

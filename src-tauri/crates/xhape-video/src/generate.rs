//! The pictures of the VJ grid's generators, made on the CPU. They are small and stretched over the
//! composition when drawn, so making one costs little; a picture that does not change keeps its
//! index, so the screens upload it once.

use std::collections::hash_map::DefaultHasher;
use std::f32::consts::PI;
use std::hash::{Hash, Hasher};
use std::time::Duration;

use xhape_project::generator::{
    ChaserOrder, ChaserPattern, Generator, OutlinePosition, TextAlign, rgb,
};
use xhape_project::mapping::Rect;

use crate::decode::Frame;

/// The size of a gradient's picture: the shape of a 16:9 composition, so its angle is the one drawn.
const GRADIENT: (u32, u32) = (256, 144);
/// The size of the noise's picture.
const NOISE: (u32, u32) = (320, 180);
/// The width of each colour bar: wide enough for the edges between bars to stay sharp when drawn.
const BAR: u32 = 256;

/// The colours of the bars, left to right: white, yellow, cyan, green, magenta, red and blue.
const BARS: [[u8; 3]; 7] = [
    [255, 255, 255],
    [255, 255, 0],
    [0, 255, 255],
    [0, 255, 0],
    [255, 0, 255],
    [255, 0, 0],
    [0, 0, 255],
];

/// The widest a text block's picture is made: a larger composition gets the same picture, stretched.
const TEXT_WIDTH: u32 = 1920;

/// When a generator's picture is wanted.
#[derive(Debug, Clone, Copy)]
pub struct Moment<'a> {
    /// How long ago the clip was launched.
    pub elapsed: Duration,
    /// The beats the grid's clock has counted, which a text block's lines step on.
    pub beats: f64,
    /// The composition's size in pixels, which a text block is drawn to the shape of.
    pub size: (u32, u32),
    /// The slices an outline can draw: each one's id and the part of the composition it takes.
    pub outlines: &'a [(String, Rect)],
}

/// Which picture `generator` shows at `moment`: the same index for the same picture, and a new
/// one each time it changes. `None` between a strobe's flashes, and for a text block with nothing
/// to show, when it shows nothing.
pub fn index(generator: &Generator, moment: Moment<'_>) -> Option<u64> {
    let elapsed = moment.elapsed;
    let step = |rate: f32| (elapsed.as_secs_f64() * f64::from(rate)) as u64;
    let phase = match *generator {
        Generator::Strobe { rate, width, .. } => {
            let at = elapsed.as_secs_f64() * f64::from(rate);
            if at.fract() >= f64::from(width) {
                return None;
            }
            // Every flash is the same picture.
            0
        }
        Generator::Noise { rate, .. } => step(rate),
        _ => 0,
    };
    let mut hash = DefaultHasher::new();
    format!("{generator:?}").hash(&mut hash);
    phase.hash(&mut hash);
    if let Generator::Outline { slices, .. } = generator {
        // The slices it draws and the shape it draws them to.
        format!("{:?}", chosen(slices, moment.outlines).collect::<Vec<_>>()).hash(&mut hash);
        moment.size.hash(&mut hash);
    }
    if matches!(generator, Generator::Chaser { .. }) {
        // The slices lit, how brightly, and the shape they are drawn to: a hard strobe is the
        // same picture for the whole of a flash, a fade is a new one as it dims.
        let lit = chase(generator, moment);
        if lit.is_empty() {
            return None;
        }
        format!("{lit:?}").hash(&mut hash);
        moment.size.hash(&mut hash);
    }
    if matches!(generator, Generator::Text { .. }) {
        // What it draws, and the shape it draws it to: the same picture for the same pair.
        generator.shown_text(moment.beats)?.hash(&mut hash);
        moment.size.hash(&mut hash);
    }
    Some(hash.finish())
}

/// The picture `generator` shows for `index` (from [`index`] at the same `moment`): opaque, but
/// for a text block, whose background is clear.
pub fn picture(generator: &Generator, index: u64, moment: Moment<'_>) -> Frame {
    if let Generator::Text { .. } = generator {
        return text(generator, index, moment);
    }
    if let Generator::Outline { .. } = generator {
        return outline(generator, index, moment);
    }
    if let Generator::Chaser { colour, .. } = generator {
        return chaser(colour, &chase(generator, moment), index, moment);
    }
    let colour = |hex: &str| rgb(hex).unwrap_or([0, 0, 0]);
    let (width, height, rgb) = match generator {
        Generator::Solid { colour: c } | Generator::Strobe { colour: c, .. } => {
            (1, 1, colour(c).to_vec())
        }
        Generator::Gradient { from, to, angle } => {
            let (w, h) = GRADIENT;
            (w, h, gradient(colour(from), colour(to), *angle, (w, h)))
        }
        Generator::Bars => {
            let row = BARS
                .iter()
                .flat_map(|bar| std::iter::repeat_n(*bar, BAR as usize))
                .flatten()
                .collect();
            (BAR * BARS.len() as u32, 1, row)
        }
        Generator::Noise { colour: c, .. } => {
            let (w, h) = NOISE;
            (w, h, noise(colour(c), index, (w, h)))
        }
        // The picture of no signal; the deck swaps in the device's own when it has one.
        Generator::LiveInput { .. } => (1, 1, vec![0, 0, 0]),
        Generator::Graph { .. } => unreachable!("drawn on the GPU"),
        Generator::Text { .. } | Generator::Outline { .. } | Generator::Chaser { .. } => {
            unreachable!("drawn above")
        }
    };
    let rgba = rgb
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|&[r, g, b]| [r, g, b, 255])
        .collect();
    Frame {
        texture: None,
        index,
        width,
        height,
        rgba,
        alpha: false,
    }
}

/// A text block's picture: the shape of the composition, with the glyphs over a clear background.
fn text(generator: &Generator, index: u64, moment: Moment<'_>) -> Frame {
    let (full_w, full_h) = (moment.size.0.max(1), moment.size.1.max(1));
    let width = full_w.min(TEXT_WIDTH);
    let height = (u64::from(full_h) * u64::from(width) / u64::from(full_w)).max(1) as u32;
    let Generator::Text {
        font,
        style,
        size,
        colour,
        opacity,
        align,
        position_x,
        position_y,
        rotation,
        tracking,
        leading,
        ..
    } = generator
    else {
        unreachable!("only a text block is drawn here")
    };
    let shown = generator.shown_text(moment.beats).unwrap_or_default();
    let block = xhape_text::Block {
        text: &shown,
        family: font,
        style,
        size: size * height as f32,
        colour: rgb(colour).unwrap_or([255, 255, 255]),
        opacity: *opacity,
        align: match align {
            TextAlign::Left => xhape_text::Align::Left,
            TextAlign::Center => xhape_text::Align::Center,
            TextAlign::Right => xhape_text::Align::Right,
        },
        centre: [position_x * width as f32, position_y * height as f32],
        rotation: *rotation,
        tracking: *tracking,
        leading: *leading,
    };
    Frame {
        texture: None,
        index,
        width,
        height,
        rgba: xhape_text::rasterise(&block, width, height),
        alpha: true,
    }
}

/// The inputs of the slices an outline draws: those of `ids`, or all of `all` when `ids` is empty.
fn chosen<'a>(ids: &'a [String], all: &'a [(String, Rect)]) -> impl Iterator<Item = &'a Rect> {
    all.iter()
        .filter(|(id, _)| ids.is_empty() || ids.contains(id))
        .map(|(_, rect)| rect)
}

/// The slices a chaser has lit at `moment` and how brightly (1 to 255), in the order it chases
/// them; empty for another generator and when nothing is lit.
fn chase(generator: &Generator, moment: Moment<'_>) -> Vec<(Rect, u8)> {
    let Generator::Chaser {
        beats,
        flash,
        fade,
        echoes,
        pattern,
        order,
        slices,
        ..
    } = generator
    else {
        return Vec::new();
    };
    let mut rects: Vec<Rect> = chosen(slices, moment.outlines).copied().collect();
    let centre = |r: &Rect| (r.x + r.width / 2.0, r.y + r.height / 2.0);
    match order {
        ChaserOrder::List => {}
        ChaserOrder::LeftToRight => rects.sort_by(|a, b| {
            let (a, b) = (centre(a), centre(b));
            a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
        }),
        ChaserOrder::TopToBottom => rects.sort_by(|a, b| {
            let (a, b) = (centre(a), centre(b));
            a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0))
        }),
    }
    if rects.is_empty() || !moment.beats.is_finite() {
        return Vec::new();
    }
    let at = moment.beats.max(0.0) / f64::from(*beats);
    let step = at.floor() as u64;
    let within = (at - at.floor()) as f32;
    let mut level = vec![0.0f32; rects.len()];
    for k in 0..=(*echoes as u64).min(step) {
        let strength = if k == 0 {
            if within < *flash {
                1.0
            } else if *fade > 0.0 {
                (1.0 - (within - flash) / fade).max(0.0)
            } else {
                0.0
            }
        } else {
            1.0 - k as f32 / (*echoes + 1.0)
        };
        for i in slices_at(*pattern, step - k, rects.len()) {
            level[i] = level[i].max(strength);
        }
    }
    rects
        .into_iter()
        .zip(level)
        .filter_map(|(rect, l)| {
            let l = (l * 255.0).round() as u8;
            (l > 0).then_some((rect, l))
        })
        .collect()
}

/// A number from `0` to `n - 1` made from `a` and `b`, the same each time.
fn scramble(a: u64, b: u64, n: usize) -> usize {
    let mut hash = DefaultHasher::new();
    (a, b).hash(&mut hash);
    (hash.finish() % n as u64) as usize
}

/// The slices, of `n` numbered from 0, a chaser's `pattern` lights at `step`.
fn slices_at(pattern: ChaserPattern, step: u64, n: usize) -> Vec<usize> {
    let size = n as u64;
    let one = match pattern {
        ChaserPattern::Forward => (step % size) as usize,
        ChaserPattern::Backward => n - 1 - (step % size) as usize,
        ChaserPattern::PingPong if n < 2 => 0,
        ChaserPattern::PingPong => {
            let along = step % (2 * size - 2);
            (if along < size {
                along
            } else {
                2 * size - 2 - along
            }) as usize
        }
        ChaserPattern::Random if n < 3 => (step % size) as usize,
        ChaserPattern::Random => {
            // Each round of `n` steps lights every slice once, in a shuffled order; a round that
            // would start where the one before ended swaps its first two.
            let round = |r: u64| {
                let mut slices: Vec<usize> = (0..n).collect();
                for i in (1..n).rev() {
                    slices.swap(i, scramble(r, i as u64, i + 1));
                }
                slices
            };
            let (r, at) = (step / size, (step % size) as usize);
            let mut now = round(r);
            if r > 0 && round(r - 1)[n - 1] == now[0] {
                now.swap(0, 1);
            }
            now[at]
        }
        ChaserPattern::OddEven => {
            return (0..n).filter(|i| *i as u64 % 2 == step % 2).collect();
        }
        ChaserPattern::All => return (0..n).collect(),
    };
    vec![one]
}

/// A chaser's picture: the shape of the composition, with each lit slice's rectangle in `colour`
/// at its brightness over a clear background. Where slices overlap, the brighter shows.
fn chaser(colour: &str, lit: &[(Rect, u8)], index: u64, moment: Moment<'_>) -> Frame {
    let (width, height) = picture_size(moment.size);
    let mut alpha = vec![0u8; width as usize * height as usize];
    // How much of the pixel from `at` to `at + 1` lies inside `from..to`.
    let cover = |at: u32, from: f32, to: f32| {
        ((at as f32 + 1.0).min(to) - (at as f32).max(from)).clamp(0.0, 1.0)
    };
    for (rect, level) in lit {
        let (x0, y0) = (rect.x * width as f32, rect.y * height as f32);
        let (x1, y1) = (
            x0 + rect.width * width as f32,
            y0 + rect.height * height as f32,
        );
        let to = |v: f32, max: u32| v.clamp(0.0, max as f32) as u32;
        for y in to(y0.floor(), height)..to(y1.ceil(), height) {
            let row = cover(y, y0, y1) * f32::from(*level);
            for x in to(x0.floor(), width)..to(x1.ceil(), width) {
                let at = &mut alpha[y as usize * width as usize + x as usize];
                *at = (*at).max((row * cover(x, x0, x1)).round() as u8);
            }
        }
    }
    let [r, g, b] = rgb(colour).unwrap_or([255, 255, 255]);
    Frame {
        texture: None,
        index,
        width,
        height,
        rgba: alpha.iter().flat_map(|&a| [r, g, b, a]).collect(),
        alpha: true,
    }
}

/// The size of the picture of a generator that is drawn to the shape of the composition.
fn picture_size((full_w, full_h): (u32, u32)) -> (u32, u32) {
    let (full_w, full_h) = (full_w.max(1), full_h.max(1));
    let width = full_w.min(TEXT_WIDTH);
    (
        width,
        (u64::from(full_h) * u64::from(width) / u64::from(full_w)).max(1) as u32,
    )
}

/// How an outline is drawn, in the pixels of its picture.
struct Stroke {
    /// Where the line is, as distances from the edge of the slice, negative inside.
    band: (f32, f32),
    radius: f32,
    fill: f32,
    length: f32,
    offset: f32,
}

/// An outline's picture: the shape of the composition, with the line over a clear background.
fn outline(generator: &Generator, index: u64, moment: Moment<'_>) -> Frame {
    let full_w = moment.size.0.max(1);
    let (width, height) = picture_size(moment.size);
    let Generator::Outline {
        colour,
        line_width,
        radius,
        fill,
        length,
        offset,
        position,
        slices,
    } = generator
    else {
        unreachable!("only an outline is drawn here")
    };
    // The line's size is in pixels of the composition; the picture may be smaller.
    let scale = width as f32 / full_w as f32;
    let line = line_width * scale;
    let stroke = Stroke {
        band: match position {
            OutlinePosition::Inside => (-line, 0.0),
            OutlinePosition::Center => (-line / 2.0, line / 2.0),
            OutlinePosition::Outside => (0.0, line),
        },
        radius: radius * scale,
        fill: *fill,
        length: *length,
        offset: *offset,
    };
    let mut alpha = vec![0u8; width as usize * height as usize];
    for rect in chosen(slices, moment.outlines) {
        stroke.draw(&mut alpha, (width, height), rect);
    }
    let [r, g, b] = rgb(colour).unwrap_or([255, 255, 255]);
    Frame {
        texture: None,
        index,
        width,
        height,
        rgba: alpha.iter().flat_map(|&a| [r, g, b, a]).collect(),
        alpha: true,
    }
}

impl Stroke {
    /// Draws the outline of `rect` (fractions of the picture) into `alpha`, keeping the most
    /// opaque of what is there and what it draws.
    fn draw(&self, alpha: &mut [u8], (w, h): (u32, u32), rect: &Rect) {
        let (x0, y0) = (rect.x * w as f32, rect.y * h as f32);
        let (x1, y1) = (x0 + rect.width * w as f32, y0 + rect.height * h as f32);
        let (hx, hy) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
        if !(hx > 0.0 && hy > 0.0) || self.length <= 0.0 {
            return;
        }
        let (cx, cy) = (x0 + hx, y0 + hy);
        let r = self.radius.min(hx).min(hy).max(0.0);
        // How far the line and its smoothing reach out of the edge and into the slice.
        let out = self.band.1.max(0.0) + 1.0;
        let inn = (-self.band.0).max(0.0) + 1.0;
        let cut = self.length < 1.0;
        let perimeter = 2.0 * ((hx - r) * 2.0 + (hy - r) * 2.0) + 2.0 * PI * r;
        let clamp = |v: f32, max: u32| v.clamp(0.0, max as f32) as u32;
        let (xa, xb) = (clamp((x0 - out).floor(), w), clamp((x1 + out).ceil(), w));
        let (ya, yb) = (clamp((y0 - out).floor(), h), clamp((y1 + out).ceil(), h));
        for y in ya..yb {
            let py = y as f32 + 0.5;
            // Rows along the straight sides, with no fill, have nothing between the two lines.
            let gap = (self.fill <= 0.0 && (py - cy).abs() <= hy - r - inn)
                .then_some((x0 + inn, x1 - inn));
            let mut x = xa;
            while x < xb {
                let px = x as f32 + 0.5;
                if let Some((from, to)) = gap
                    && px > from
                    && px < to
                {
                    x = to.ceil() as u32;
                    continue;
                }
                let (u, v) = (px - cx, py - cy);
                let (qx, qy) = (u.abs() - (hx - r), v.abs() - (hy - r));
                let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
                let mut line = (self.band.1 - d + 0.5).clamp(0.0, 1.0)
                    * (d - self.band.0 + 0.5).clamp(0.0, 1.0);
                if cut && line > 0.0 {
                    let along = perimeter_at(u, v, (hx, hy), r) / perimeter;
                    let past = (along - self.offset).rem_euclid(1.0) * perimeter;
                    line *= (past + 0.5).clamp(0.0, 1.0)
                        * (self.length * perimeter - past + 0.5).clamp(0.0, 1.0);
                }
                let cover = line.max((0.5 - d).clamp(0.0, 1.0) * self.fill);
                let at = &mut alpha[y as usize * w as usize + x as usize];
                *at = (*at).max((cover * 255.0).round() as u8);
                x += 1;
            }
        }
    }
}

/// How far along the perimeter of a rounded rectangle of half sizes `half` and corner radius `r`
/// the point nearest to `(u, v)` is, from the middle of the slice: clockwise from where the top
/// edge starts, which is the top left corner when it is sharp.
fn perimeter_at(u: f32, v: f32, (hx, hy): (f32, f32), r: f32) -> f32 {
    let (a, b) = (hx - r, hy - r);
    let (straight_x, straight_y) = (2.0 * a, 2.0 * b);
    let arc = PI * r / 2.0;
    let (dx, dy) = (u.abs() - a, v.abs() - b);
    // Where each side and corner starts: top, top right, right, bottom right, bottom, bottom
    // left, left and top left.
    let start = [
        0.0,
        straight_x,
        straight_x + arc,
        straight_x + arc + straight_y,
        straight_x + 2.0 * arc + straight_y,
        2.0 * straight_x + 2.0 * arc + straight_y,
        2.0 * straight_x + 3.0 * arc + straight_y,
        2.0 * straight_x + 3.0 * arc + 2.0 * straight_y,
    ];
    if dx > 0.0 && dy > 0.0 {
        let (from_vertical, from_horizontal) = (r * dx.atan2(dy), r * dy.atan2(dx));
        return match (u > 0.0, v > 0.0) {
            (true, false) => start[1] + from_vertical,
            (true, true) => start[3] + from_horizontal,
            (false, true) => start[5] + from_vertical,
            (false, false) => start[7] + from_horizontal,
        };
    }
    let on_vertical_side = if dx > 0.0 {
        true
    } else if dy > 0.0 {
        false
    } else {
        // Inside the straight parts: the nearer side.
        hx - u.abs() < hy - v.abs()
    };
    if on_vertical_side {
        if u > 0.0 {
            start[2] + (v + b).clamp(0.0, straight_y)
        } else {
            start[6] + (b - v).clamp(0.0, straight_y)
        }
    } else if v < 0.0 {
        start[0] + (u + a).clamp(0.0, straight_x)
    } else {
        start[4] + (a - u).clamp(0.0, straight_x)
    }
}

/// From `from` to `to` along `angle` degrees over a picture of `size`, as RGB.
fn gradient(from: [u8; 3], to: [u8; 3], angle: f32, size: (u32, u32)) -> Vec<u8> {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let (sin, cos) = angle.to_radians().sin_cos();
    // Half the length of the picture along the direction, so the ends are its corners.
    let reach = ((w * cos).abs() + (h * sin).abs()) / 2.0;
    let mut out = Vec::with_capacity((size.0 * size.1 * 3) as usize);
    for y in 0..size.1 {
        for x in 0..size.0 {
            let along = (x as f32 + 0.5 - w / 2.0) * cos + (y as f32 + 0.5 - h / 2.0) * sin;
            let t = (along / reach.max(f32::EPSILON) + 1.0) / 2.0;
            out.extend((0..3).map(|c| {
                (f32::from(from[c]) + (f32::from(to[c]) - f32::from(from[c])) * t)
                    .round()
                    .clamp(0.0, 255.0) as u8
            }));
        }
    }
    out
}

/// Random snow of `colour` over a picture of `size`, as RGB: the same for the same `seed`.
fn noise(colour: [u8; 3], seed: u64, size: (u32, u32)) -> Vec<u8> {
    // xorshift64*: fast, and never stuck at zero.
    let mut state = seed | 1;
    let mut out = Vec::with_capacity((size.0 * size.1 * 3) as usize);
    for _ in 0..size.0 * size.1 {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let level = (state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 56) as u16;
        out.extend(colour.map(|c| (u16::from(c) * level / 255) as u8));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Moment<'static> {
        Moment {
            elapsed: Duration::from_millis(ms),
            beats: 0.0,
            size: (160, 90),
            outlines: &[],
        }
    }

    fn on_beat(beats: f64) -> Moment<'static> {
        Moment { beats, ..at(0) }
    }

    fn text(json: serde_json::Value) -> Generator {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn a_solid_colour_should_be_one_pixel_that_never_changes() {
        let solid = Generator::Solid {
            colour: "#ff8000".into(),
        };
        let index = index(&solid, at(0)).unwrap();
        assert_eq!(super::index(&solid, at(5000)), Some(index));
        let frame = picture(&solid, index, at(0));
        assert_eq!((frame.width, frame.height), (1, 1));
        assert_eq!(frame.rgba, [255, 128, 0, 255]);
        let other = Generator::Solid {
            colour: "#ff8001".into(),
        };
        assert_ne!(
            super::index(&other, at(0)),
            Some(index),
            "new colour, new upload"
        );
    }

    #[test]
    fn a_strobe_should_flash_for_its_width_of_each_period() {
        let strobe = Generator::Strobe {
            colour: "#ffffff".into(),
            rate: 4.0,
            width: 0.25,
        };
        // A period of 250 ms: on for the first 62.5 ms of it.
        assert!(index(&strobe, at(0)).is_some());
        assert!(index(&strobe, at(60)).is_some());
        assert!(index(&strobe, at(100)).is_none());
        assert!(index(&strobe, at(260)).is_some());
    }

    #[test]
    fn a_gradient_should_run_from_one_colour_to_the_other() {
        let left_to_right = gradient([0, 0, 0], [255, 255, 255], 0.0, (4, 1));
        let reds: Vec<u8> = left_to_right.chunks(3).map(|p| p[0]).collect();
        assert!(reds.windows(2).all(|w| w[0] < w[1]), "{reds:?}");
        let top_to_bottom = gradient([0, 0, 0], [255, 0, 0], 90.0, (1, 4));
        assert!(top_to_bottom[0] < top_to_bottom[9]);
    }

    #[test]
    fn noise_should_change_with_its_rate() {
        let noise = Generator::Noise {
            colour: "#ffffff".into(),
            rate: 10.0,
        };
        let first = index(&noise, at(0));
        assert_eq!(index(&noise, at(90)), first);
        assert_ne!(index(&noise, at(110)), first);
        let a = picture(&noise, first.unwrap(), at(0));
        assert_eq!(a.rgba.len(), (NOISE.0 * NOISE.1 * 4) as usize);
        assert!(
            a.rgba.chunks(4).any(|p| p[0] != a.rgba[0]),
            "not one flat grey"
        );
    }

    #[test]
    fn the_bars_should_have_sharp_edges() {
        let bars = picture(&Generator::Bars, 0, at(0));
        assert_eq!(bars.width, BAR * 7);
        let red = |x: u32| bars.rgba[(x * 4) as usize];
        assert_eq!((red(BAR - 1), red(BAR * 3)), (255, 0), "white then cyan");
    }

    #[test]
    fn a_static_text_should_keep_its_index_and_a_changed_one_get_a_new_one() {
        let block = text(serde_json::json!({ "kind": "text", "text": "XHAPE" }));
        let first = index(&block, at(0)).unwrap();
        assert_eq!(
            index(&block, at(9000)),
            Some(first),
            "drawn once, not each frame"
        );
        assert_eq!(
            index(&block, on_beat(40.0)),
            Some(first),
            "beats mean nothing to all lines"
        );
        let other = text(serde_json::json!({ "kind": "text", "text": "XHAPE!" }));
        assert_ne!(index(&other, at(0)), Some(first));
        let bigger = Moment {
            size: (320, 180),
            ..at(0)
        };
        assert_ne!(
            index(&block, bigger),
            Some(first),
            "another composition, another picture"
        );
        assert_eq!(
            index(
                &text(serde_json::json!({ "kind": "text", "text": " " })),
                at(0)
            ),
            None
        );
    }

    #[test]
    fn a_text_block_should_draw_clear_pixels_in_the_shape_of_the_composition() {
        let block = text(serde_json::json!({
            "kind": "text", "text": "Canción", "colour": "#ff8000", "font": "No Such Family 7"
        }));
        let frame = picture(&block, index(&block, at(0)).unwrap(), at(0));
        assert_eq!((frame.width, frame.height, frame.alpha), (160, 90, true));
        assert_eq!(frame.rgba[..4], [255, 128, 0, 0], "a corner is clear");
        assert!(
            frame.rgba.chunks(4).any(|p| p[3] > 200),
            "and the glyphs are lit"
        );
        let huge = Moment {
            size: (3840, 2160),
            ..at(0)
        };
        let frame = picture(&block, 0, huge);
        assert_eq!(
            (frame.width, frame.height),
            (TEXT_WIDTH, 1080),
            "capped, with the same shape"
        );
    }

    #[test]
    fn a_text_block_in_one_line_mode_should_draw_the_line_of_the_beat() {
        let block = text(serde_json::json!({
            "kind": "text", "text": "WWWWWW\nii", "lines": "one", "advance": 1
        }));
        let (first, second) = (index(&block, on_beat(0.0)), index(&block, on_beat(1.0)));
        assert_ne!(first, second);
        assert_eq!(
            index(&block, on_beat(2.0)),
            first,
            "wraps to the first line"
        );
        let ink = |m: Moment<'_>| {
            let frame = picture(&block, index(&block, m).unwrap(), m);
            frame.rgba.chunks(4).filter(|p| p[3] > 0).count()
        };
        assert!(
            ink(on_beat(0.0)) > ink(on_beat(1.0)) * 2,
            "a wide line, then a narrow one"
        );
    }

    /// An outline of `json` over one slice, the whole picture or the middle of it, drawn at 160x90.
    fn outlined(json: serde_json::Value, slices: &[(String, Rect)]) -> Frame {
        let mut full = serde_json::json!({ "kind": "outline" });
        full.as_object_mut()
            .unwrap()
            .extend(json.as_object().unwrap().clone());
        let generator: Generator = serde_json::from_value(full).unwrap();
        let moment = Moment {
            outlines: slices,
            ..at(0)
        };
        picture(&generator, index(&generator, moment).unwrap(), moment)
    }

    fn whole() -> Vec<(String, Rect)> {
        vec![("a".into(), Rect::FULL)]
    }

    fn middle() -> Vec<(String, Rect)> {
        let rect = Rect {
            x: 0.25,
            y: 0.25,
            width: 0.5,
            height: 0.5,
        };
        vec![("a".into(), rect)]
    }

    fn alpha_at(frame: &Frame, x: u32, y: u32) -> u8 {
        frame.rgba[((y * frame.width + x) * 4 + 3) as usize]
    }

    #[test]
    fn an_outline_should_colour_the_edge_of_a_slice_and_fill_it_on_request() {
        let line = outlined(serde_json::json!({ "colour": "#ff8000" }), &whole());
        assert_eq!((line.width, line.height, line.alpha), (160, 90, true));
        assert_eq!(line.rgba[..3], [255, 128, 0]);
        assert_eq!(alpha_at(&line, 0, 45), 255, "the edge");
        assert_eq!(alpha_at(&line, 159, 45), 255);
        assert_eq!(alpha_at(&line, 80, 0), 255);
        assert_eq!(alpha_at(&line, 80, 45), 0, "the middle is clear");
        let filled = outlined(serde_json::json!({ "fill": 1.0 }), &whole());
        assert_eq!(alpha_at(&filled, 80, 45), 255);
        let rounded = outlined(serde_json::json!({ "radius": 30.0 }), &whole());
        assert_eq!(alpha_at(&rounded, 0, 0), 0, "a rounded corner is cut");
        assert_eq!(alpha_at(&rounded, 80, 0), 255);
    }

    #[test]
    fn an_outline_should_sit_inside_on_or_outside_the_edge() {
        let at = |position: &str, x: u32| {
            let frame = outlined(
                serde_json::json!({ "position": position, "lineWidth": 4.0 }),
                &middle(),
            );
            alpha_at(&frame, x, 45)
        };
        // The slice spans x 40 to 120.
        assert_eq!((at("inside", 38), at("inside", 41)), (0, 255));
        assert_eq!((at("outside", 38), at("outside", 41)), (255, 0));
        assert_eq!((at("center", 38), at("center", 41)), (255, 255));
        assert_eq!(at("center", 44), 0);
    }

    #[test]
    fn an_outline_should_draw_the_part_of_the_perimeter_its_length_and_offset_pick() {
        let part = |offset: f32| {
            outlined(
                serde_json::json!({ "length": 0.25, "offset": offset }),
                &whole(),
            )
        };
        let start = part(0.0);
        assert_eq!(alpha_at(&start, 10, 0), 255, "the top edge's start");
        assert_eq!(alpha_at(&start, 10, 89), 0, "not the bottom edge");
        assert_eq!(alpha_at(&start, 0, 45), 0, "nor the left edge");
        let moved = part(0.5);
        assert_eq!(alpha_at(&moved, 10, 0), 0);
        assert_eq!(
            alpha_at(&moved, 150, 89),
            255,
            "half way round, the bottom right"
        );
        let wrapped = part(0.9);
        assert_eq!(alpha_at(&wrapped, 0, 45), 255, "wraps past the start");
        assert_eq!(alpha_at(&wrapped, 10, 0), 255);
        assert_eq!(alpha_at(&wrapped, 80, 89), 0);
    }

    #[test]
    fn an_outline_should_draw_only_the_slices_asked_for_and_nothing_without() {
        let two = vec![
            ("a".to_owned(), Rect::FULL),
            ("b".to_owned(), middle()[0].1),
        ];
        let only_b = outlined(serde_json::json!({ "slices": ["b"] }), &two);
        assert_eq!(alpha_at(&only_b, 0, 45), 0);
        assert_eq!(alpha_at(&only_b, 41, 45), 255);
        let all = outlined(serde_json::json!({}), &two);
        assert_eq!((alpha_at(&all, 0, 45), alpha_at(&all, 41, 45)), (255, 255));
        let none = outlined(serde_json::json!({ "fill": 1.0 }), &[]);
        assert!(none.rgba.chunks(4).all(|p| p[3] == 0));
        let unknown = outlined(serde_json::json!({ "slices": ["gone"] }), &two);
        assert!(unknown.rgba.chunks(4).all(|p| p[3] == 0));
    }

    #[test]
    fn a_static_outline_should_keep_its_index_until_it_or_its_slices_change() {
        let outline: Generator = serde_json::from_str(r#"{"kind":"outline"}"#).unwrap();
        let with = |slices: &'static [(String, Rect)], ms: u64| Moment {
            outlines: slices,
            ..at(ms)
        };
        let whole: &'static [(String, Rect)] = whole().leak();
        let first = index(&outline, with(whole, 0)).unwrap();
        assert_eq!(index(&outline, with(whole, 9000)), Some(first));
        let moved: &'static [(String, Rect)] = middle().leak();
        assert_ne!(index(&outline, with(moved, 0)), Some(first));
        let thicker: Generator =
            serde_json::from_str(r#"{"kind":"outline","lineWidth":9}"#).unwrap();
        assert_ne!(index(&thicker, with(whole, 0)), Some(first));
    }

    /// `n` slices side by side, each a tenth of the picture wide, in the order given by `xs`.
    fn row(xs: &[f32]) -> Vec<(String, Rect)> {
        xs.iter()
            .enumerate()
            .map(|(i, &x)| {
                let rect = Rect {
                    x,
                    y: 0.0,
                    width: 0.1,
                    height: 1.0,
                };
                (i.to_string(), rect)
            })
            .collect()
    }

    fn chased(json: serde_json::Value) -> Generator {
        let mut full = serde_json::json!({ "kind": "chaser" });
        full.as_object_mut()
            .unwrap()
            .extend(json.as_object().unwrap().clone());
        serde_json::from_value(full).unwrap()
    }

    /// The slices (by id) a chaser lights `beats` in, with their brightness.
    fn lit(generator: &Generator, slices: &[(String, Rect)], beats: f64) -> Vec<(String, u8)> {
        let moment = Moment {
            outlines: slices,
            ..on_beat(beats)
        };
        let ids = |rect: &Rect| slices.iter().find(|(_, r)| r == rect).unwrap().0.clone();
        chase(generator, moment)
            .iter()
            .map(|(rect, level)| (ids(rect), *level))
            .collect()
    }

    fn only(generator: &Generator, slices: &[(String, Rect)], beats: f64) -> String {
        let seen = lit(generator, slices, beats);
        assert_eq!(seen.len(), 1, "{seen:?}");
        seen[0].0.clone()
    }

    #[test]
    fn a_chaser_should_step_its_slices_with_the_beats() {
        let three = row(&[0.0, 0.3, 0.6]);
        let every_two = chased(serde_json::json!({ "beats": 2.0, "flash": 1.0 }));
        let seen: Vec<_> = [0.0, 1.9, 2.0, 4.0, 6.0]
            .map(|b| only(&every_two, &three, b))
            .into();
        assert_eq!(seen, ["0", "0", "1", "2", "0"]);
        let sequence = |pattern: &str| -> Vec<String> {
            let g = chased(serde_json::json!({ "pattern": pattern, "flash": 1.0 }));
            (0..8).map(|b| only(&g, &three, f64::from(b))).collect()
        };
        assert_eq!(
            sequence("forward"),
            ["0", "1", "2", "0", "1", "2", "0", "1"]
        );
        assert_eq!(
            sequence("backward"),
            ["2", "1", "0", "2", "1", "0", "2", "1"]
        );
        assert_eq!(
            sequence("pingPong"),
            ["0", "1", "2", "1", "0", "1", "2", "1"]
        );
    }

    #[test]
    fn a_random_chaser_should_never_repeat_a_slice_and_be_the_same_each_time() {
        for n in 2..=6 {
            let slices = row(&(0..n).map(|i| i as f32 * 0.15).collect::<Vec<_>>());
            let g = chased(serde_json::json!({ "pattern": "random" }));
            let seq: Vec<_> = (0..300).map(|b| only(&g, &slices, f64::from(b))).collect();
            assert!(seq.windows(2).all(|w| w[0] != w[1]), "{n}: {seq:?}");
            let again: Vec<_> = (0..300).map(|b| only(&g, &slices, f64::from(b))).collect();
            assert_eq!(seq, again);
            let distinct: std::collections::HashSet<_> = seq.iter().collect();
            assert_eq!(distinct.len(), n, "every slice comes up");
        }
    }

    #[test]
    fn a_chaser_should_light_odd_and_even_slices_or_all_of_them() {
        let four = row(&[0.0, 0.2, 0.4, 0.6]);
        let ids = |g: &Generator, b: f64| -> Vec<String> {
            lit(g, &four, b).into_iter().map(|(id, _)| id).collect()
        };
        let odd_even = chased(serde_json::json!({ "pattern": "oddEven" }));
        assert_eq!(ids(&odd_even, 0.0), ["0", "2"]);
        assert_eq!(ids(&odd_even, 1.0), ["1", "3"]);
        assert_eq!(ids(&odd_even, 2.0), ["0", "2"]);
        let all = chased(serde_json::json!({ "pattern": "all" }));
        assert_eq!(ids(&all, 3.0), ["0", "1", "2", "3"]);
    }

    #[test]
    fn a_chaser_should_flash_fade_and_echo() {
        let three = row(&[0.0, 0.3, 0.6]);
        let g = |json: serde_json::Value| chased(json);
        let hard = g(serde_json::json!({ "flash": 0.25 }));
        assert_eq!(lit(&hard, &three, 1.1), [("1".to_owned(), 255)]);
        assert!(lit(&hard, &three, 1.3).is_empty(), "off after the flash");
        let moment = Moment {
            outlines: &three,
            ..on_beat(1.3)
        };
        assert_eq!(index(&hard, moment), None);
        let fading = g(serde_json::json!({ "flash": 0.5, "fade": 0.5 }));
        assert_eq!(lit(&fading, &three, 1.25), [("1".to_owned(), 255)]);
        assert_eq!(lit(&fading, &three, 1.75), [("1".to_owned(), 128)]);
        assert!(lit(&fading, &three, 1.99)[0].1 < 10);
        let echoing = g(serde_json::json!({ "echoes": 2.0, "pattern": "forward" }));
        let seen = lit(&echoing, &three, 2.0);
        assert_eq!(
            seen,
            [
                ("0".to_owned(), 85),
                ("1".to_owned(), 170),
                ("2".to_owned(), 255)
            ]
        );
        assert_eq!(
            lit(&echoing, &three, 0.0),
            [("0".to_owned(), 255)],
            "none before the start"
        );
    }

    #[test]
    fn a_chaser_should_number_its_slices_by_position_on_request() {
        let slices = vec![
            (
                "a".to_owned(),
                Rect {
                    x: 0.6,
                    y: 0.0,
                    width: 0.2,
                    height: 0.2,
                },
            ),
            (
                "b".to_owned(),
                Rect {
                    x: 0.0,
                    y: 0.6,
                    width: 0.2,
                    height: 0.2,
                },
            ),
            (
                "c".to_owned(),
                Rect {
                    x: 0.3,
                    y: 0.3,
                    width: 0.2,
                    height: 0.2,
                },
            ),
        ];
        let seq = |order: &str| -> Vec<String> {
            let g = chased(serde_json::json!({ "order": order }));
            (0..3).map(|b| only(&g, &slices, f64::from(b))).collect()
        };
        assert_eq!(seq("list"), ["a", "b", "c"]);
        assert_eq!(seq("leftToRight"), ["b", "c", "a"]);
        assert_eq!(seq("topToBottom"), ["a", "c", "b"]);
        let only_c = chased(serde_json::json!({ "slices": ["c"] }));
        assert_eq!(only(&only_c, &slices, 2.0), "c");
        assert!(lit(&chased(serde_json::json!({})), &[], 0.0).is_empty());
    }

    #[test]
    fn a_chaser_should_draw_the_lit_slices_and_redraw_only_when_they_change() {
        let slices = vec![
            (
                "a".to_owned(),
                Rect {
                    x: 0.0,
                    y: 0.0,
                    width: 0.5,
                    height: 1.0,
                },
            ),
            (
                "b".to_owned(),
                Rect {
                    x: 0.5,
                    y: 0.0,
                    width: 0.5,
                    height: 1.0,
                },
            ),
        ];
        let g = chased(serde_json::json!({ "colour": "#ff8000", "flash": 1.0 }));
        let at = |beats: f64| Moment {
            outlines: &slices,
            ..on_beat(beats)
        };
        let frame = picture(&g, index(&g, at(1.0)).unwrap(), at(1.0));
        assert_eq!((frame.width, frame.height, frame.alpha), (160, 90, true));
        assert_eq!(frame.rgba[..3], [255, 128, 0]);
        assert_eq!(alpha_at(&frame, 120, 45), 255, "slice b");
        assert_eq!(alpha_at(&frame, 40, 45), 0, "not slice a");
        assert_eq!(index(&g, at(1.0)), index(&g, at(1.5)), "the same flash");
        assert_ne!(index(&g, at(1.0)), index(&g, at(2.0)));
        // A rectangle with a fractional edge is partly covered there.
        let part = vec![(
            "a".to_owned(),
            Rect {
                x: 0.0,
                y: 0.0,
                width: 0.5 + 0.25 / 160.0,
                height: 1.0,
            },
        )];
        let m = Moment {
            outlines: &part,
            ..on_beat(0.0)
        };
        let edge = picture(&g, index(&g, m).unwrap(), m);
        assert_eq!((alpha_at(&edge, 79, 5), alpha_at(&edge, 80, 5)), (255, 64));
    }
}

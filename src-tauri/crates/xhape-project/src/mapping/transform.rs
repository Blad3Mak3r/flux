//! One canvas gesture can move several shapes or a subset of their vertices.

use serde::{Deserialize, Serialize};

use super::*;
use crate::{ProjectError, Result};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MappingTransform {
    targets: Vec<Target>,
    gesture: Gesture,
    viewport: Size,
    snap: Option<Snap>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    SliceInput,
    SliceOutput,
    Mask,
}

#[derive(Debug, Deserialize)]
struct Target {
    kind: Kind,
    id: String,
    points: Option<Vec<usize>>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Gesture {
    Move {
        from: Point,
        to: Point,
    },
    Scale {
        from: Point,
        to: Point,
        anchor: Option<Point>,
    },
    Rotate {
        from: Point,
        to: Point,
        anchor: Option<Point>,
    },
}

#[derive(Debug, Deserialize)]
struct Snap {
    grid: Option<Point>,
    #[serde(default)]
    geometry: bool,
    tolerance: f32,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum MappingGeometryEdit {
    SliceInput { id: String, input: Rect },
    SliceOutput { id: String, corners: [Point; 4] },
    Mask { id: String, points: Vec<Point> },
}

#[derive(Debug, Serialize)]
pub struct MappingGuide {
    axis: char,
    value: f32,
}

#[derive(Debug, Serialize)]
pub struct MappingPreview {
    edits: Vec<MappingGeometryEdit>,
    guides: Vec<MappingGuide>,
    segments: Vec<Segment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
struct Segment {
    from: Point,
    to: Point,
}

struct Shape<'a> {
    target: &'a Target,
    original: Vec<Point>,
    selected: Vec<usize>,
    // Input rectangles and masks stay inside the image. Slice output can extend beyond it.
    reach: f32,
}

fn invalid(why: &str) -> ProjectError {
    ProjectError::Invalid(format!("video mapping transform: {why}"))
}

fn rect_corners(rect: Rect) -> [Point; 4] {
    FULL_CORNERS.map(|p| Point {
        x: rect.x + p.x * rect.width,
        y: rect.y + p.y * rect.height,
    })
}

fn center(points: &[Point]) -> Point {
    let mut min = points[0];
    let mut max = min;
    for point in &points[1..] {
        min.x = min.x.min(point.x);
        min.y = min.y.min(point.y);
        max.x = max.x.max(point.x);
        max.y = max.y.max(point.y);
    }
    Point {
        x: (min.x + max.x) / 2.0,
        y: (min.y + max.y) / 2.0,
    }
}

impl<'a> Shape<'a> {
    fn read(screen: &VideoScreen, target: &'a Target) -> Result<Self> {
        let original = match target.kind {
            Kind::SliceInput | Kind::SliceOutput => {
                let slice = screen
                    .slices
                    .iter()
                    .find(|s| s.id == target.id)
                    .ok_or_else(|| invalid("unknown slice"))?;
                if target.kind == Kind::SliceInput {
                    rect_corners(slice.input).to_vec()
                } else {
                    slice.corners.to_vec()
                }
            }
            Kind::Mask => screen
                .masks
                .iter()
                .find(|m| m.id == target.id)
                .ok_or_else(|| invalid("unknown mask"))?
                .points
                .clone(),
        };
        let selected = match &target.points {
            None => (0..original.len()).collect(),
            Some(indices) => {
                if target.kind == Kind::SliceInput
                    || indices.is_empty()
                    || indices
                        .iter()
                        .enumerate()
                        .any(|(i, index)| *index >= original.len() || indices[..i].contains(index))
                {
                    return Err(invalid("invalid vertex selection"));
                }
                indices.clone()
            }
        };
        Ok(Self {
            target,
            original,
            selected,
            reach: if target.kind == Kind::SliceOutput {
                CORNER_REACH
            } else {
                0.0
            },
        })
    }

    fn geometry_edit(self, points: Vec<Point>) -> Result<MappingGeometryEdit> {
        let id = self.target.id.clone();
        Ok(match self.target.kind {
            Kind::SliceInput => MappingGeometryEdit::SliceInput {
                id,
                input: Rect {
                    x: points[0].x,
                    y: points[0].y,
                    width: (points[2].x - points[0].x).max(MIN_SIDE),
                    height: (points[2].y - points[0].y).max(MIN_SIDE),
                },
            },
            Kind::SliceOutput => MappingGeometryEdit::SliceOutput {
                id,
                corners: points
                    .try_into()
                    .map_err(|_| invalid("invalid slice corners"))?,
            },
            Kind::Mask => MappingGeometryEdit::Mask { id, points },
        })
    }
}

fn stationary_geometry(
    screen: &VideoScreen,
    targets: &[Shape<'_>],
    input: bool,
) -> (Vec<Point>, Vec<Segment>) {
    let mut points = FULL_CORNERS.to_vec();
    points.push(center(&FULL_CORNERS));
    let mut segments = Vec::new();
    let mut add = |kind: Kind, id: &str, geometry: &[Point]| {
        let target = targets
            .iter()
            .find(|s| s.target.kind == kind && s.target.id == id);
        let fixed = |index| target.is_none_or(|shape| !shape.selected.contains(&index));
        points.extend(
            geometry
                .iter()
                .enumerate()
                .filter_map(|(index, point)| fixed(index).then_some(*point)),
        );
        for (index, &from) in geometry
            .iter()
            .enumerate()
            .filter(|(index, _)| fixed(*index))
        {
            let next = (index + 1) % geometry.len();
            let to = geometry[next];
            // Axis-aligned edges already provide horizontal or vertical guides.
            if fixed(next) && from.x != to.x && from.y != to.y {
                segments.push(Segment { from, to });
            }
        }
        if target.is_none() {
            points.push(center(geometry));
        }
    };
    for slice in screen.slices.iter().filter(|s| !s.hidden) {
        if input {
            add(Kind::SliceInput, &slice.id, &rect_corners(slice.input));
        } else {
            add(Kind::SliceOutput, &slice.id, &slice.corners);
        }
    }
    if !input {
        for mask in screen.masks.iter().filter(|m| !m.hidden) {
            add(Kind::Mask, &mask.id, &mask.points);
        }
    }
    (points, segments)
}

fn segment_snap(
    points: &[Point],
    segments: &[Segment],
    viewport: Size,
    tolerance: f32,
) -> Option<(Point, Segment, f32)> {
    let pixels = |point: Point| Point {
        x: point.x * viewport.width,
        y: point.y * viewport.height,
    };
    let dot = |a: Point, b: Point| a.x * b.x + a.y * b.y;
    let mut best: Option<(Point, Segment, f32)> = None;
    for &segment in segments {
        let edge = difference(segment.to, segment.from);
        let edge_px = pixels(edge);
        let length_squared = dot(edge_px, edge_px);
        if length_squared <= f32::EPSILON {
            continue;
        }
        for &point in points {
            let offset = difference(point, segment.from);
            let t = dot(pixels(offset), edge_px) / length_squared;
            if !(0.0..=1.0).contains(&t) {
                continue;
            }
            let delta = Point {
                x: edge.x * t - offset.x,
                y: edge.y * t - offset.y,
            };
            let delta_px = pixels(delta);
            let distance = delta_px.x.hypot(delta_px.y);
            if distance <= tolerance && best.is_none_or(|(_, _, old)| distance < old) {
                best = Some((delta, segment, distance));
            }
        }
    }
    best
}

fn nearest_snap(
    moving: impl Iterator<Item = f32>,
    stationary: &[f32],
    grid: Option<f32>,
    tolerance: f32,
) -> Option<(f32, f32)> {
    moving
        .flat_map(|value| {
            let grid_line = grid.map(|step| (value / step).round() * step);
            stationary
                .iter()
                .copied()
                .chain(grid_line)
                .map(move |guide| (guide - value, guide))
        })
        .filter(|(delta, _)| delta.abs() <= tolerance)
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
}

fn snapped(
    points: &[Point],
    stationary: &[Point],
    viewport: Size,
    snap: Option<&Snap>,
) -> (Point, Vec<MappingGuide>) {
    let mut delta = Point { x: 0.0, y: 0.0 };
    let mut guides = Vec::new();
    if let Some(snap) = snap {
        let xs: Vec<_> = stationary.iter().map(|p| p.x).collect();
        let ys: Vec<_> = stationary.iter().map(|p| p.y).collect();
        if let Some((x, value)) = nearest_snap(
            points.iter().map(|p| p.x),
            &xs,
            snap.grid.map(|p| p.x).filter(|step| *step > 0.0),
            snap.tolerance / viewport.width,
        ) {
            delta.x = x;
            guides.push(MappingGuide { axis: 'x', value });
        }
        if let Some((y, value)) = nearest_snap(
            points.iter().map(|p| p.y),
            &ys,
            snap.grid.map(|p| p.y).filter(|step| *step > 0.0),
            snap.tolerance / viewport.height,
        ) {
            delta.y = y;
            guides.push(MappingGuide { axis: 'y', value });
        }
    }
    (delta, guides)
}

fn translated(point: Point, delta: Point) -> Point {
    Point {
        x: point.x + delta.x,
        y: point.y + delta.y,
    }
}

fn difference(to: Point, from: Point) -> Point {
    Point {
        x: to.x - from.x,
        y: to.y - from.y,
    }
}

fn rotate(point: Point, anchor: Point, viewport: Size, angle: f64) -> Point {
    let (sin, cos) = angle.sin_cos();
    let offset = difference(point, anchor);
    let width = f64::from(viewport.width);
    let height = f64::from(viewport.height);
    let x = f64::from(offset.x) * width;
    let y = f64::from(offset.y) * height;
    translated(
        anchor,
        Point {
            x: ((x * cos - y * sin) / width) as f32,
            y: ((x * sin + y * cos) / height) as f32,
        },
    )
}

fn shortest_angle(angle: f64) -> f64 {
    let pi = std::f64::consts::PI;
    (angle + pi).rem_euclid(2.0 * pi) - pi
}

// Project each target line onto the vertex's circle and choose the smallest correction.
fn snap_rotation(
    selected: &[Point],
    stationary: &[Point],
    anchor: Point,
    viewport: Size,
    angle: f64,
    snap: &Snap,
) -> Option<(f64, MappingGuide)> {
    let mut best: Option<(f64, MappingGuide)> = None;
    for point in selected {
        let point = rotate(*point, anchor, viewport, angle);
        let offset = difference(point, anchor);
        let x = f64::from(offset.x) * f64::from(viewport.width);
        let y = f64::from(offset.y) * f64::from(viewport.height);
        let radius = x.hypot(y);
        if radius <= f64::EPSILON {
            continue;
        }
        let bearing = y.atan2(x);
        for (axis, value, center, size, grid) in [
            (
                'x',
                point.x,
                anchor.x,
                viewport.width,
                snap.grid.map(|p| p.x),
            ),
            (
                'y',
                point.y,
                anchor.y,
                viewport.height,
                snap.grid.map(|p| p.y),
            ),
        ] {
            let grid_line = grid
                .filter(|step| *step > 0.0)
                .map(|step| (value / step).round() * step);
            let lines = stationary
                .iter()
                .map(|point| if axis == 'x' { point.x } else { point.y });
            for line in lines.chain(grid_line) {
                if (line - value).abs() * size > snap.tolerance {
                    continue;
                }
                let ratio = f64::from(line - center) * f64::from(size) / radius;
                if !(-1.0..=1.0).contains(&ratio) {
                    continue;
                }
                let bearings = if axis == 'x' {
                    [ratio.acos(), -ratio.acos()]
                } else {
                    [ratio.asin(), std::f64::consts::PI - ratio.asin()]
                };
                for target in bearings {
                    let delta = shortest_angle(target - bearing);
                    let travel = 2.0 * radius * (delta / 2.0).sin().abs();
                    if travel <= f64::from(snap.tolerance)
                        && best
                            .as_ref()
                            .is_none_or(|(previous, _)| delta.abs() < previous.abs())
                    {
                        best = Some((delta, MappingGuide { axis, value: line }));
                    }
                }
            }
        }
    }
    best
}

fn snap_rotation_segment(
    selected: &[Point],
    segments: &[Segment],
    anchor: Point,
    viewport: Size,
    angle: f64,
    tolerance: f32,
) -> Option<(f64, Segment)> {
    let pixels = |point: Point| {
        let offset = difference(point, anchor);
        (
            f64::from(offset.x) * f64::from(viewport.width),
            f64::from(offset.y) * f64::from(viewport.height),
        )
    };
    let mut best: Option<(f64, Segment)> = None;
    for &point in selected {
        let (x, y) = pixels(point);
        let radius = x.hypot(y);
        if radius <= f64::EPSILON {
            continue;
        }
        let bearing = y.atan2(x) + angle;
        let (sin, cos) = bearing.sin_cos();
        let (current_x, current_y) = (radius * cos, radius * sin);
        for &segment in segments {
            let (ax, ay) = pixels(segment.from);
            let (bx, by) = pixels(segment.to);
            let (dx, dy) = (bx - ax, by - ay);
            let tolerance = f64::from(tolerance);
            if current_x < ax.min(bx) - tolerance
                || current_x > ax.max(bx) + tolerance
                || current_y < ay.min(by) - tolerance
                || current_y > ay.max(by) + tolerance
            {
                continue;
            }
            let length_sq = dx * dx + dy * dy;
            if length_sq <= f64::EPSILON {
                continue;
            }
            let closest = -(ax * dx + ay * dy) / length_sq;
            let perpendicular_sq = (ax + dx * closest).powi(2) + (ay + dy * closest).powi(2);
            if perpendicular_sq > radius * radius {
                continue;
            }
            let span = ((radius * radius - perpendicular_sq) / length_sq).sqrt();
            for t in [closest - span, closest + span] {
                if !(0.0..=1.0).contains(&t) {
                    continue;
                }
                let delta = shortest_angle((ay + dy * t).atan2(ax + dx * t) - bearing);
                if 2.0 * radius * (delta / 2.0).sin().abs() <= tolerance
                    && best.is_none_or(|(old, _)| delta.abs() < old.abs())
                {
                    best = Some((delta, segment));
                }
            }
        }
    }
    best
}

// Limit everyone by the same fraction of the gesture to keep their relative arrangement.
fn limit(before: f32, after: f32, min: f32, max: f32) -> f32 {
    if after < min {
        (min - before) / (after - before)
    } else if after > max {
        (max - before) / (after - before)
    } else {
        1.0
    }
}

/// Calculates the geometry and guides shown during a gesture and committed on release.
pub fn preview_mapping_transform(
    screen: &VideoScreen,
    transform: &MappingTransform,
) -> Result<MappingPreview> {
    validate(&screen.slices)?;
    validate_masks(&screen.masks)?;
    let MappingTransform {
        targets,
        gesture,
        viewport,
        snap,
    } = transform;
    if targets.is_empty() || targets.len() > MAX_SLICES + MAX_MASKS {
        return Err(invalid("invalid number of targets"));
    }
    let input = targets[0].kind == Kind::SliceInput;
    let (from, mut to, anchor) = match *gesture {
        Gesture::Move { from, to } => (from, to, None),
        Gesture::Scale { from, to, anchor } | Gesture::Rotate { from, to, anchor } => {
            (from, to, anchor)
        }
    };
    let valid_point = |p: Point| {
        [p.x, p.y]
            .into_iter()
            .all(|v| v.is_finite() && v.abs() <= 10_000.0)
    };
    if !valid_point(from)
        || !valid_point(to)
        || anchor.is_some_and(|p| !valid_point(p))
        || ![viewport.width, viewport.height]
            .into_iter()
            .all(|v| v.is_finite() && v > 0.0)
        || snap.as_ref().is_some_and(|s| {
            !s.tolerance.is_finite()
                || s.tolerance < 0.0
                || s.grid
                    .is_some_and(|p| !valid_point(p) || p.x < 0.0 || p.y < 0.0)
        })
    {
        return Err(invalid("invalid pointer, viewport or snapping settings"));
    }
    if input && matches!(gesture, Gesture::Rotate { .. }) {
        return Err(invalid("input rectangles cannot rotate"));
    }
    let mut shapes = Vec::with_capacity(targets.len());
    for (index, target) in targets.iter().enumerate() {
        if input != (target.kind == Kind::SliceInput)
            || targets[..index]
                .iter()
                .any(|t| t.kind == target.kind && t.id == target.id)
        {
            return Err(invalid("repeated target or mixed stages"));
        }
        shapes.push(Shape::read(screen, target)?);
    }
    let selected: Vec<_> = shapes
        .iter()
        .flat_map(|shape| shape.selected.iter().map(|&i| shape.original[i]))
        .collect();
    let anchor = anchor.unwrap_or_else(|| {
        if selected.len() == 1 {
            center(&shapes[0].original)
        } else {
            center(&selected)
        }
    });
    let (stationary, stationary_segments) = if snap.as_ref().is_some_and(|s| s.geometry) {
        stationary_geometry(screen, &shapes, input)
    } else {
        (Vec::new(), Vec::new())
    };
    let moving = match gesture {
        Gesture::Move { .. } => selected
            .iter()
            .copied()
            .chain([center(&selected)])
            .map(|point| translated(point, difference(to, from)))
            .collect(),
        Gesture::Scale { .. } => vec![to],
        Gesture::Rotate { .. } => Vec::new(),
    };
    let (mut correction, mut guides) = snapped(&moving, &stationary, *viewport, snap.as_ref());
    let mut segments = Vec::new();
    let start = difference(from, anchor);
    if matches!(gesture, Gesture::Scale { .. }) {
        if start.x.abs() < f32::EPSILON {
            correction.x = 0.0;
            guides.retain(|guide| guide.axis != 'x');
        }
        if start.y.abs() < f32::EPSILON {
            correction.y = 0.0;
            guides.retain(|guide| guide.axis != 'y');
        }
    }
    let free_axes = !matches!(gesture, Gesture::Scale { .. })
        || (start.x.abs() >= f32::EPSILON && start.y.abs() >= f32::EPSILON);
    if free_axes
        && let Some((delta, segment, distance)) = snap
            .as_ref()
            .and_then(|snap| segment_snap(&moving, &stationary_segments, *viewport, snap.tolerance))
        && (guides.is_empty()
            || distance < (correction.x * viewport.width).hypot(correction.y * viewport.height))
    {
        correction = delta;
        guides.clear();
        segments.push(segment);
    }
    to = translated(to, correction);
    let end = difference(to, anchor);
    let angle = |p: Point| {
        (f64::from(p.y) * f64::from(viewport.height))
            .atan2(f64::from(p.x) * f64::from(viewport.width))
    };
    let mut rotation = shortest_angle(angle(end) - angle(start));
    if matches!(gesture, Gesture::Rotate { .. }) {
        if let Some(snap) = snap {
            let axis = snap_rotation(&selected, &stationary, anchor, *viewport, rotation, snap);
            let segment = snap_rotation_segment(
                &selected,
                &stationary_segments,
                anchor,
                *viewport,
                rotation,
                snap.tolerance,
            );
            if let Some((correction, segment)) = segment
                && axis
                    .as_ref()
                    .is_none_or(|(delta, _)| correction.abs() < delta.abs())
            {
                rotation = shortest_angle(rotation + correction);
                segments.push(segment);
            } else if let Some((correction, guide)) = axis {
                rotation = shortest_angle(rotation + correction);
                guides.push(guide);
            }
        }
        let inside = |angle| {
            shapes.iter().all(|shape| {
                let range = -shape.reach..=1.0 + shape.reach;
                shape.selected.iter().all(|&index| {
                    let point = rotate(shape.original[index], anchor, *viewport, angle);
                    range.contains(&point.x) && range.contains(&point.y)
                })
            })
        };
        if !inside(rotation) {
            let mut lower = 0.0;
            let mut upper = 1.0;
            for _ in 0..24 {
                let middle = (lower + upper) / 2.0;
                if inside(rotation * middle) {
                    lower = middle;
                } else {
                    upper = middle;
                }
            }
            rotation *= lower;
            guides.clear();
            segments.clear();
        }
    }
    let factor = |from: f32, to: f32| {
        if from.abs() < f32::EPSILON {
            1.0
        } else {
            (to / from).max(0.001)
        }
    };
    let changed: Vec<_> = shapes
        .iter()
        .map(|shape| {
            let mut after = shape.original.clone();
            for &index in &shape.selected {
                let before = after[index];
                let offset = difference(before, anchor);
                after[index] = match gesture {
                    Gesture::Move { .. } => translated(before, difference(to, from)),
                    Gesture::Scale { .. } => translated(
                        anchor,
                        Point {
                            x: offset.x * factor(start.x, end.x),
                            y: offset.y * factor(start.y, end.y),
                        },
                    ),
                    Gesture::Rotate { .. } => rotate(before, anchor, *viewport, rotation),
                };
            }
            after
        })
        .collect();
    let mut fraction = Point { x: 1.0, y: 1.0 };
    for (shape, after) in shapes.iter().zip(&changed) {
        for (before, point) in shape.original.iter().zip(after) {
            if !point.x.is_finite() || !point.y.is_finite() {
                return Err(invalid("transformed point out of range"));
            }
            fraction.x = fraction
                .x
                .min(limit(before.x, point.x, -shape.reach, 1.0 + shape.reach));
            fraction.y = fraction
                .y
                .min(limit(before.y, point.y, -shape.reach, 1.0 + shape.reach));
        }
        if input {
            let before = difference(shape.original[2], shape.original[0]);
            let size = difference(after[2], after[0]);
            fraction.x = fraction.x.min(limit(before.x, size.x, MIN_SIDE, 1.0));
            fraction.y = fraction.y.min(limit(before.y, size.y, MIN_SIDE, 1.0));
        }
    }
    guides.retain(|guide| {
        if guide.axis == 'x' {
            fraction.x == 1.0
        } else {
            fraction.y == 1.0
        }
    });
    if fraction.x < 1.0 || fraction.y < 1.0 {
        segments.clear();
    }
    let x = fraction.x.clamp(0.0, 1.0);
    let y = fraction.y.clamp(0.0, 1.0);
    let edits = shapes
        .into_iter()
        .zip(changed)
        .map(|(shape, mut after)| {
            for (point, before) in after.iter_mut().zip(&shape.original) {
                point.x = before.x + (point.x - before.x) * x;
                point.y = before.y + (point.y - before.y) * y;
                point.x = point.x.clamp(-shape.reach, 1.0 + shape.reach);
                point.y = point.y.clamp(-shape.reach, 1.0 + shape.reach);
            }
            shape.geometry_edit(after)
        })
        .collect::<Result<_>>()?;
    Ok(MappingPreview {
        edits,
        guides,
        segments,
    })
}

/// Applies the same gesture as the preview to the current screen.
pub fn apply_mapping_transform(
    screen: &mut VideoScreen,
    transform: &MappingTransform,
) -> Result<()> {
    let preview = preview_mapping_transform(screen, transform)?;
    for edit in preview.edits {
        match edit {
            MappingGeometryEdit::SliceInput { id, input } => {
                apply(
                    &mut screen.slices,
                    MappingOp::SetInput { id, input },
                    String::new,
                )?;
            }
            MappingGeometryEdit::SliceOutput { id, corners } => {
                apply(
                    &mut screen.slices,
                    MappingOp::SetCorners { id, corners },
                    String::new,
                )?;
            }
            MappingGeometryEdit::Mask { id, points } => {
                edit_masks(
                    &mut screen.masks,
                    MaskOp::SetPoints { id, points },
                    String::new,
                )?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn screen() -> VideoScreen {
        let mut screen = screens(&[]).remove(0);
        screen.slices = added();
        screen.slices[0].id = "slice".into();
        edit_masks(&mut screen.masks, MaskOp::Add, || "mask".into()).unwrap();
        screen
    }

    #[test]
    fn preview_and_commit_match_for_mixed_geometry() {
        let mut screen = screen();
        let transform = serde_json::from_value(json!({
            "targets": [
                {"kind": "sliceOutput", "id": "slice", "points": [2]},
                {"kind": "mask", "id": "mask"}
            ],
            "gesture": {"kind": "move", "from": {"x": 0.0, "y": 0.0}, "to": {"x": 0.09, "y": 0.0}},
            "viewport": {"width": 100, "height": 100},
            "snap": {"grid": {"x": 0.5, "y": 0.0}, "tolerance": 2}
        }))
        .unwrap();
        let preview = preview_mapping_transform(&screen, &transform).unwrap();
        assert_eq!(
            serde_json::to_value(&preview.guides).unwrap(),
            json!([{"axis": "x", "value": 0.5}])
        );
        apply_mapping_transform(&mut screen, &transform).unwrap();
        assert_eq!(
            preview.edits,
            [
                MappingGeometryEdit::SliceOutput {
                    id: "slice".into(),
                    corners: screen.slices[0].corners
                },
                MappingGeometryEdit::Mask {
                    id: "mask".into(),
                    points: screen.masks[0].points.clone()
                },
            ]
        );
        assert_eq!(screen.slices[0].corners[0], FULL_CORNERS[0]);
        assert!((screen.slices[0].corners[2].x - 1.1).abs() < 0.0001);
    }

    #[test]
    fn a_stale_vertex_rejects_the_entire_selection() {
        let mut screen = screen();
        let original = screen.clone();
        let transform = serde_json::from_value(json!({
            "targets": [
                {"kind": "sliceOutput", "id": "slice"},
                {"kind": "mask", "id": "mask", "points": [4]}
            ],
            "gesture": {"kind": "move", "from": {"x": 0.0, "y": 0.0}, "to": {"x": 0.1, "y": 0.1}},
            "viewport": {"width": 100, "height": 100}
        }))
        .unwrap();
        assert!(apply_mapping_transform(&mut screen, &transform).is_err());
        assert_eq!(screen, original);
    }

    #[test]
    fn input_rectangles_scale_together_and_stay_inside_the_canvas() {
        let mut screen = screen();
        let input = Rect {
            x: 0.25,
            y: 0.25,
            width: 0.25,
            height: 0.25,
        };
        screen.slices[0].input = input;
        let mut other = screen.slices[0].clone();
        other.id = "other".into();
        other.input.x = 0.5;
        screen.slices.push(other);
        let transform = serde_json::from_value(json!({
            "targets": [{"kind": "sliceInput", "id": "slice"}, {"kind": "sliceInput", "id": "other"}],
            "gesture": {
                "kind": "scale", "from": {"x": 0.75, "y": 0.25}, "to": {"x": 1.25, "y": 0.25},
                "anchor": {"x": 0.25, "y": 0.25}
            },
            "viewport": {"width": 100, "height": 100}
        })).unwrap();
        apply_mapping_transform(&mut screen, &transform).unwrap();
        assert_eq!(
            screen.slices[0].input,
            Rect {
                width: 0.375,
                ..input
            }
        );
        assert_eq!(
            screen.slices[1].input,
            Rect {
                x: 0.625,
                width: 0.375,
                ..input
            }
        );
    }

    #[test]
    fn rotation_snaps_the_vertex_without_changing_its_pixel_radius() {
        let mut screen = screen();
        let transform = serde_json::from_value(json!({
            "targets": [{"kind": "mask", "id": "mask", "points": [0]}],
            "gesture": {
                "kind": "rotate", "from": {"x": 0.4, "y": 0.4}, "to": {"x": 0.553, "y": 0.306},
                "anchor": {"x": 0.5, "y": 0.5}
            },
            "viewport": {"width": 200, "height": 100},
            "snap": {"grid": {"x": 0.55, "y": 0.0}, "tolerance": 3}
        }))
        .unwrap();
        let preview = preview_mapping_transform(&screen, &transform).unwrap();
        assert_eq!(preview.guides[0].axis, 'x');
        apply_mapping_transform(&mut screen, &transform).unwrap();
        let point = screen.masks[0].points[0];
        assert!((point.x - 0.55).abs() < 0.0001);
        let radius = |point: Point| ((point.x - 0.5) * 200.0).hypot((point.y - 0.5) * 100.0);
        assert!((radius(point) - radius(Point { x: 0.4, y: 0.4 })).abs() < 0.0001);
    }

    #[test]
    fn moving_a_vertex_can_snap_onto_an_inclined_mask_edge() {
        let mut screen = screen();
        let from = Point { x: 0.2, y: 0.2 };
        let to = Point { x: 0.9, y: 0.4 };
        screen.masks[0].points = vec![from, to, Point { x: 0.3, y: 0.8 }];
        let transform = serde_json::from_value(json!({
            "targets": [{"kind": "sliceOutput", "id": "slice", "points": [0]}],
            "gesture": {"kind": "move", "from": {"x": 0.0, "y": 0.0}, "to": {"x": 0.74, "y": 0.36}},
            "viewport": {"width": 200, "height": 100},
            "snap": {"geometry": true, "tolerance": 3}
        }))
        .unwrap();
        let preview = preview_mapping_transform(&screen, &transform).unwrap();
        assert_eq!(preview.segments, [Segment { from, to }]);
        apply_mapping_transform(&mut screen, &transform).unwrap();
        let point = difference(screen.slices[0].corners[0], from);
        let edge = difference(to, from);
        assert!((point.x * edge.y - point.y * edge.x).abs() < 0.0001);
    }

    #[test]
    fn rotating_a_vertex_can_snap_onto_an_inclined_mask_edge() {
        let mut screen = screen();
        let from = Point { x: 0.2, y: 0.2 };
        let to = Point { x: 0.9, y: 0.4 };
        screen.masks[0].points = vec![from, to, Point { x: 0.3, y: 0.8 }];
        screen.slices[0].corners[0] = Point { x: 0.7, y: 0.35 };
        let transform = serde_json::from_value(json!({
            "targets": [{"kind": "sliceOutput", "id": "slice", "points": [0]}],
            "gesture": {
                "kind": "rotate", "from": {"x": 0.7, "y": 0.35}, "to": {"x": 0.7, "y": 0.3575},
                "anchor": {"x": 0.5, "y": 0.35}
            },
            "viewport": {"width": 200, "height": 100},
            "snap": {"geometry": true, "tolerance": 3}
        }))
        .unwrap();
        let preview = preview_mapping_transform(&screen, &transform).unwrap();
        assert_eq!(preview.segments, [Segment { from, to }]);
        apply_mapping_transform(&mut screen, &transform).unwrap();
        let point = difference(screen.slices[0].corners[0], from);
        let edge = difference(to, from);
        assert!((point.x * edge.y - point.y * edge.x).abs() < 0.0001);
    }
}

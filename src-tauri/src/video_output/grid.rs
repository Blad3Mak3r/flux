use super::*;

/// What a frame of the VJ grid is drawn from.
pub(crate) struct GridSources<'a> {
    pub grid: &'a crate::vj_commands::SharedGrid,
    pub modulation: &'a crate::modulation::SharedModulation,
    pub deck: &'a SharedDeck,
    /// The last frame the output windows made, shared among them; `None` evaluates every time.
    /// With the session revision the grid was copied at.
    pub shared: Option<(&'a SharedFrame, u64)>,
}

/// How long a frame evaluated for one window is reused by the others: windows on the same refresh
/// ask a few milliseconds apart, and a refresh is 16.7 ms at 60 Hz.
pub(super) const SHARED_FRAME: Duration = Duration::from_millis(4);

/// The grid frame evaluated last, by the window that came first.
pub(crate) type SharedFrame = Mutex<Option<SharedGrid>>;

/// A [`GridFrame`] with what it was evaluated for and when.
pub(crate) struct SharedGrid {
    pub(super) at: Instant,
    /// The session revision it was evaluated for: every window copies the grid at the same revisions.
    pub(super) revision: u64,
    pub(super) size: (u32, u32),
    pub(super) frame: Arc<GridFrame>,
}

impl SharedGrid {
    /// Whether `frame` is young enough to show again for the grid at `revision` in a
    /// composition of `size`.
    pub(super) fn serves(&self, revision: u64, size: (u32, u32), now: Instant) -> bool {
        self.revision == revision
            && self.size == size
            && now.saturating_duration_since(self.at) < SHARED_FRAME
    }
}

/// The grid at one frame: the pictures the deck shows, how the groups look, the clock and the
/// composition's effects. The output windows and the recorder both draw from it.
#[derive(Default)]
pub(crate) struct GridFrame {
    pub shown: Vec<xhape_video::Shown>,
    pub looks: Vec<xhape_video::GroupLook>,
    pub routes: Vec<RouteLook>,
    pub time: xhape_render::Time,
    pub post: xhape_render::Post,
}

/// Moves the grid's clock on to now: what is playing, the instant, and the clock the modulation
/// runs on.
pub(super) fn tick_grid(
    grid: &crate::vj_commands::SharedGrid,
    vj: &xhape_project::vj::Vj,
    bpm: f64,
) -> (
    xhape_video::GridPlay,
    xhape_project::playhead::Tick,
    xhape_project::vj_modulation::Clock,
) {
    let (play, now) = {
        let mut grid = grid.lock().unwrap_or_else(PoisonError::into_inner);
        let now = grid.tick(vj, bpm);
        (grid.play.clone(), now)
    };
    let clock = xhape_project::vj_modulation::Clock {
        seconds: now.time.as_secs_f64(),
        beats: now.beats,
    };
    (play, now, clock)
}

/// The frame of the grid for one window: the one another window made less than [`SHARED_FRAME`]
/// ago for the same `vj` and `size` when `sources` shares them, else a new one (see
/// [`evaluate`]). Windows on the same refresh so evaluate the grid once, not once each.
pub(crate) fn grid_frame(
    vj: &xhape_project::vj::Vj,
    bpm: f64,
    sources: &GridSources<'_>,
    drawn: &mut Option<xhape_project::vj::Vj>,
    size: (u32, u32),
    outlines: &[(String, xhape_project::mapping::Rect)],
    dt: f32,
) -> Arc<GridFrame> {
    // Held while evaluating, so a window that comes meanwhile waits for this frame and uses it.
    let mut shared = sources.shared.map(|(shared, revision)| {
        (
            shared.lock().unwrap_or_else(PoisonError::into_inner),
            revision,
        )
    });
    if let Some((Some(last), revision)) = shared.as_ref().map(|(g, r)| (g.as_ref(), *r))
        && last.serves(revision, size, Instant::now())
    {
        return Arc::clone(&last.frame);
    }
    let frame = Arc::new(evaluate(vj, bpm, sources, drawn, size, outlines, dt));
    if let Some((shared, revision)) = shared.as_mut() {
        **shared = Some(SharedGrid {
            at: Instant::now(),
            revision: *revision,
            size,
            frame: Arc::clone(&frame),
        });
    }
    frame
}

/// Moves the grid's clock on and gathers what `vj` shows at `bpm` beats a minute, `dt` seconds after
/// the frame before, in a composition of `size`. `drawn` is the grid with its modulated values,
/// kept between frames and patched; it is reset when `vj` changes. `outlines` are the slices an
/// outline generator draws.
fn evaluate(
    vj: &xhape_project::vj::Vj,
    bpm: f64,
    sources: &GridSources<'_>,
    drawn: &mut Option<xhape_project::vj::Vj>,
    size: (u32, u32),
    outlines: &[(String, xhape_project::mapping::Rect)],
    dt: f32,
) -> GridFrame {
    let (play, now, clock) = tick_grid(sources.grid, vj, bpm);
    let beats = now.beats;
    // What is drawn is the grid with its modulated values; the stored one is not changed.
    let drawn = sources.modulation.draw(vj, drawn, clock);
    let shown = sources
        .deck
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
        .map(|deck| deck.show_grid(drawn, &play, now, size, outlines))
        .unwrap_or_default();
    let post = if play.blackout() {
        xhape_render::Post::default()
    } else {
        composition_post(drawn, clock, dt).with_graph_mixer(
            &drawn.graphs,
            xhape_render::Time {
                seconds: clock.seconds,
                beats,
            },
            bpm,
            sources.modulation.bands(),
        )
    };
    let mut looks = play.group_looks(drawn);
    looks.extend(play.transition_looks(drawn, now));
    GridFrame {
        shown,
        looks,
        routes: route_looks(&play, drawn),
        time: xhape_render::Time {
            seconds: clock.seconds,
            beats,
        },
        post,
    }
}

/// A layer's inputs and visual settings before it is mixed with its neighbours.
#[derive(Clone)]
pub(crate) struct RouteLook {
    id: String,
    source: Option<String>,
    mask: Option<String>,
    route_only: bool,
    opacity: f32,
    blend: xhape_project::vj::Blend,
    mixer: Option<xhape_project::vj::LayerMixer>,
    group: Option<String>,
    transform: xhape_project::vj::Transform,
    effects: Vec<xhape_project::vj::Effect>,
    effects_wet: f32,
}

pub(super) fn route_looks(
    play: &xhape_video::GridPlay,
    vj: &xhape_project::vj::Vj,
) -> Vec<RouteLook> {
    if !vj
        .layers
        .iter()
        .any(|layer| layer.route_only || layer.source_layer.is_some() || layer.mask_layer.is_some())
    {
        return Vec::new();
    }
    vj.layers
        .iter()
        .rev()
        .map(|layer| RouteLook {
            id: layer.id.clone(),
            source: layer.source_layer.clone(),
            mask: layer.mask_layer.clone(),
            route_only: layer.route_only,
            opacity: play.level(vj, layer),
            blend: layer.blend,
            mixer: layer.mixer.clone(),
            group: layer.group.clone(),
            transform: layer.transform,
            effects: xhape_project::vj_effects::active_effects(&layer.effects)
                .filter(|_| layer.effects_wet > 0.0)
                .cloned()
                .collect(),
            effects_wet: layer.effects_wet,
        })
        .collect()
}

/// The mixer graph `mixer` names, when it is in `library`: what mixes a picture or a group in
/// place of its blend. Without the graph, the blend draws.
fn mixer_source<'a>(
    library: Option<&'a xhape_project::graph::Library>,
    mixer: Option<&'a xhape_project::vj::LayerMixer>,
    progress: f32,
) -> Option<xhape_render::MixerSource<'a>> {
    let mixer = mixer?;
    Some(xhape_render::MixerSource {
        patch: library?.mixer(&mixer.patch)?,
        values: &mixer.values,
        progress,
    })
}

pub(super) fn masks_of(masks: &[xhape_project::mapping::Mask]) -> Vec<Mask> {
    masks
        .iter()
        .filter(|mask| !mask.hidden)
        .map(|mask| Mask {
            points: mask.points.iter().map(|p| [p.x, p.y]).collect(),
            invert: mask.invert,
        })
        .collect()
}

pub(super) fn quad_of(slice: &xhape_project::mapping::Slice) -> Quad {
    let r = &slice.input;
    Quad {
        input: [r.x, r.y, r.width, r.height],
        corners: slice.corners.map(|p| [p.x, p.y]),
        soft: [
            slice.soft_edge.left,
            slice.soft_edge.right,
            slice.soft_edge.top,
            slice.soft_edge.bottom,
        ],
        gamma: slice.soft_edge.gamma,
    }
}

/// How the groups and the layers mixing a transition are drawn `now`.
pub(super) fn looks_of(
    play: &xhape_video::GridPlay,
    vj: &xhape_project::vj::Vj,
    now: xhape_project::playhead::Tick,
) -> Vec<xhape_video::GroupLook> {
    let mut looks = play.group_looks(vj);
    looks.extend(play.transition_looks(vj, now));
    looks
}

/// The slices an outline generator draws: the visible ones of the enabled screens.
pub(crate) fn outlines(session: &SharedSession) -> Vec<(String, xhape_project::mapping::Rect)> {
    let screens = session
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .video_screens();
    xhape_project::mapping::outline_inputs(&screens)
}

/// The composition: the size the clips are sized into, the slices cut and the card drawn.
pub(crate) fn composition_size(session: &SharedSession) -> (u32, u32) {
    crate::video_commands::picture_size(session)
        .filter(|&(w, h)| {
            let sides = xhape_project::mapping::COMPOSITION_SIDES;
            sides.contains(&w) && sides.contains(&h)
        })
        .unwrap_or(CARD_SIZE)
}

/// What to draw of `shown` (topmost first) in a composition of `composition` pixels, the bottom
/// first: from the top down to the first picture that hides everything under it. The pictures of
/// a group are drawn as one item, with the group's look in `looks`; a group that has none (it is
/// bypassed or left out by the solos) shows nothing.
pub(crate) fn items<'a>(
    shown: &'a [xhape_video::Shown],
    media: &'a [Vec<GraphMedia<'a>>],
    looks: &'a [xhape_video::GroupLook],
    library: Option<&'a xhape_project::graph::Library>,
    composition: (u32, u32),
    time: xhape_render::Time,
    keep_underlay: bool,
) -> Vec<xhape_render::Item<'a>> {
    use xhape_render::{Group, Item};
    let mut items = Vec::new();
    let mut first = 0;
    for run in shown.chunk_by(|a, b| a.layer.group == b.layer.group) {
        let look = run[0]
            .layer
            .group
            .as_ref()
            .and_then(|id| looks.iter().find(|look| &look.id == id));
        // A transition mixes the two pictures, so the one arriving does not hide the other.
        let (inner, mut hides) = run_pictures(
            run,
            media.get(first..).unwrap_or_default(),
            composition,
            library,
            time.beats,
            (keep_underlay && run[0].layer.group.is_none())
                || look.is_some_and(|look| look.transition.is_some()),
        );
        first += run.len();
        match &run[0].layer.group {
            None => items.extend(inner.into_iter().rev().map(Item::Picture)),
            Some(_) => {
                let Some(look) = look else {
                    continue;
                };
                if inner.is_empty() {
                    continue;
                }
                let effects = xhape_render::Effects::new(&look.effects, time);
                let graph_effects = stack_effects(&look.effects, library, time, look.effects_wet);
                let mixer = mixer_source(library, look.mixer.as_ref(), 1.0);
                let transition = look.transition.as_ref().and_then(|mix| {
                    static NO_VALUES: std::collections::BTreeMap<String, f32> =
                        std::collections::BTreeMap::new();
                    Some(xhape_render::MixerSource {
                        patch: library?.mixer(&mix.patch)?,
                        values: &NO_VALUES,
                        progress: mix.progress,
                    })
                });
                hides &= graph_effects.is_none()
                    && mixer.is_none()
                    && look.blend == xhape_project::vj::Blend::Alpha
                    && look.opacity >= 1.0
                    && effects.is_identity();
                items.push(Item::Group(Group {
                    pictures: inner,
                    graph_effects,
                    opacity: look.opacity,
                    blend: blend(look.blend),
                    mixer,
                    transition,
                    effects,
                }));
            }
        }
        if hides && !keep_underlay {
            break;
        }
    }
    items.reverse();
    items
}

/// Draw the referenced layers in dependency order, then mix their pictures in grid order.
#[allow(clippy::too_many_arguments)]
pub(crate) fn routed_items<'a>(
    shown: &'a [xhape_video::Shown],
    media: &'a [Vec<GraphMedia<'a>>],
    looks: &'a [xhape_video::GroupLook],
    routes: &'a [RouteLook],
    library: Option<&'a xhape_project::graph::Library>,
    composition: (u32, u32),
    (time, keep_underlay): (xhape_render::Time, bool),
    scope: Option<&Scope>,
) -> Vec<xhape_render::Item<'a>> {
    use xhape_render::{Group, Item};
    if routes.is_empty() {
        return items(
            shown,
            media,
            looks,
            library,
            composition,
            time,
            keep_underlay,
        );
    }
    let route_index = |id: &str| routes.iter().position(|route| route.id == id);
    let mut inputs = vec![None; routes.len()];
    let mut outputs = Vec::new();
    let bare = |index| Picture {
        id: 0,
        width: composition.0,
        height: composition.1,
        pixels: Pixels::Routed(index),
        graph: None,
        graph_effects: None,
        projection: None,
        place: [0.0, 0.0, 1.0, 1.0],
        opacity: 1.0,
        blend: xhape_render::Blend::Alpha,
        mixer: None,
        effects: Default::default(),
        nearest: false,
    };
    let mut by_track = std::collections::HashMap::new();
    let mut at = 0;
    for run in shown.chunk_by(|a, b| a.layer.track == b.layer.track) {
        by_track.insert(
            run[0].layer.track.as_str(),
            (run, media.get(at..).unwrap_or_default()),
        );
        at += run.len();
    }
    let run_pictures_for = |id: &str| {
        by_track
            .get(id)
            .map(|(shown, media)| {
                run_pictures(shown, media, composition, library, time.beats, true).0
            })
            .unwrap_or_default()
    };
    for (index, route) in routes.iter().enumerate() {
        let source = route.source.as_deref().and_then(route_index);
        let mask = route.mask.as_deref().and_then(route_index);
        let needed = source.is_some()
            || mask.is_some()
            || routes.iter().any(|other| {
                other.source.as_deref() == Some(&route.id)
                    || other.mask.as_deref() == Some(&route.id)
            });
        if !needed {
            continue;
        }
        let transition = by_track
            .get(route.id.as_str())
            .filter(|_| source.is_none())
            .and_then(|(shown, _)| shown[0].layer.group.as_deref())
            .filter(|id| route.group.as_deref() != Some(*id))
            .and_then(|id| looks.iter().find(|look| look.id == id));
        let mut pictures = Vec::new();
        if route.opacity > 0.0 {
            if let Some(source) = source {
                if let Some(projection) = xhape_render::Projection::new(
                    [0.0, 0.0, 1.0, 1.0],
                    Default::default(),
                    route.transform,
                    [0.0; 4],
                    composition,
                ) {
                    pictures.push(Picture {
                        projection: Some(projection),
                        opacity: route.opacity,
                        effects: xhape_render::Effects::new(&route.effects, time),
                        graph_effects: stack_effects(
                            &route.effects,
                            library,
                            time,
                            route.effects_wet,
                        ),
                        ..bare(source)
                    });
                }
            } else {
                pictures = run_pictures_for(&route.id);
                for (i, picture) in pictures.iter_mut().enumerate() {
                    picture.mixer = None;
                    if transition.is_none() || i == 0 {
                        picture.blend = xhape_render::Blend::Alpha;
                    }
                }
            }
        }
        let opacity = transition.map_or(1.0, |look| look.opacity);
        let transition = transition
            .and_then(|look| look.transition.as_ref())
            .and_then(|mix| {
                static NO_VALUES: std::collections::BTreeMap<String, f32> =
                    std::collections::BTreeMap::new();
                Some(xhape_render::MixerSource {
                    patch: library?.mixer(&mix.patch)?,
                    values: &NO_VALUES,
                    progress: mix.progress,
                })
            });
        inputs[index] = Some((
            [source, mask],
            Item::Route {
                index,
                pictures,
                mask,
                opacity,
                transition,
            },
        ));
    }
    let captured = inputs.iter().map(Option::is_some).collect::<Vec<_>>();
    // At most the grid's layer count, and a valid project never has a cycle.
    let mut completed = vec![false; routes.len()];
    while let Some(index) = inputs.iter().position(|entry| {
        entry.as_ref().is_some_and(|(dependencies, _)| {
            dependencies.iter().flatten().all(|index| completed[*index])
        })
    }) {
        if let Some((_, item)) = inputs[index].take() {
            outputs.push(item);
            completed[index] = true;
        }
    }
    let mut shown_items = Vec::new();
    for run in routes.chunk_by(|a, b| a.group == b.group) {
        let mut grouped = Vec::new();
        for route in run {
            let selected = match scope {
                Some(Scope::Layer(id)) => &route.id == id,
                Some(Scope::Group(id)) => route.group.as_ref() == Some(id),
                None => true,
            };
            if !selected
                || (route.route_only && !matches!(scope, Some(Scope::Layer(_))))
                || route.opacity <= 0.0
            {
                continue;
            }
            let Some(index) = route_index(&route.id) else {
                continue;
            };
            let isolated = matches!(scope, Some(Scope::Layer(_)));
            let pictures = if captured[index] {
                vec![Picture {
                    blend: if isolated {
                        xhape_render::Blend::Alpha
                    } else {
                        blend(route.blend)
                    },
                    mixer: if isolated {
                        None
                    } else {
                        mixer_source(library, route.mixer.as_ref(), 1.0)
                    },
                    ..bare(index)
                }]
            } else if route.group.is_none() && !isolated {
                if let Some((shown, media)) = by_track.get(route.id.as_str()) {
                    let mut layer = items(shown, media, looks, library, composition, time, true);
                    layer.reverse();
                    shown_items.extend(layer);
                }
                continue;
            } else {
                run_pictures_for(&route.id)
            };
            if route.group.is_some() && !isolated {
                grouped.extend(pictures.into_iter().rev());
            } else {
                shown_items.extend(pictures.into_iter().rev().map(Item::Picture));
            }
        }
        if !grouped.is_empty()
            && let Some(look) = run[0]
                .group
                .as_deref()
                .and_then(|id| looks.iter().find(|look| look.id == id))
        {
            grouped.reverse();
            shown_items.push(Item::Group(Group {
                pictures: grouped,
                graph_effects: stack_effects(&look.effects, library, time, look.effects_wet),
                opacity: look.opacity,
                blend: blend(look.blend),
                mixer: mixer_source(library, look.mixer.as_ref(), 1.0),
                transition: None,
                effects: xhape_render::Effects::new(&look.effects, time),
            }));
        }
    }
    if shown_items.is_empty() {
        return shown_items;
    }
    outputs.extend(shown_items.into_iter().rev());
    outputs
}

/// The pictures of `shown` (topmost first) without groups, the bottom first.
#[cfg(test)]
pub(super) fn pictures(
    shown: &[xhape_video::Shown],
    composition: (u32, u32),
    beats: f64,
) -> Vec<Picture<'_>> {
    run_pictures(shown, &[], composition, None, beats, false).0
}

/// The pictures of the media nodes of each of `shown`'s graphs, which [`items`] draws them with:
/// built first, because the pictures borrow them.
pub(crate) fn graph_media(shown: &[xhape_video::Shown]) -> Vec<Vec<GraphMedia<'_>>> {
    shown
        .iter()
        .map(|shown| media_pictures(&shown.layer.clip, &shown.media))
        .collect()
}

/// The pictures of `media`, the media nodes of the graph clip `clip`.
pub(crate) fn media_pictures<'a>(
    clip: &str,
    media: &'a [xhape_video::ShownMedia],
) -> Vec<GraphMedia<'a>> {
    media
        .iter()
        .filter_map(|media| {
            let frame = media.frame.as_ref()?;
            let mut hash = DefaultHasher::new();
            (clip, &media.node, frame.index).hash(&mut hash);
            Some(GraphMedia {
                node: &media.node,
                id: hash.finish(),
                width: frame.width,
                height: frame.height,
                pixels: frame_pixels(frame),
            })
        })
        .collect()
}

fn frame_pixels(frame: &xhape_video::Frame) -> Pixels<'_> {
    match &frame.texture {
        Some((xhape_video::Texture::Bc1, blocks)) => Pixels::Bc1(blocks),
        Some((xhape_video::Texture::Bc3, blocks)) => Pixels::Bc3(blocks),
        Some((xhape_video::Texture::Yuv(format), planes)) => Pixels::Yuv(planes, *format),
        None => Pixels::Rgba(&frame.rgba),
    }
}

fn run_pictures<'a>(
    shown: &'a [xhape_video::Shown],
    media: &'a [Vec<GraphMedia<'a>>],
    composition: (u32, u32),
    library: Option<&'a xhape_project::graph::Library>,
    beats: f64,
    keep_underlay: bool,
) -> (Vec<Picture<'a>>, bool) {
    let mut pictures = Vec::new();
    let mut hides = false;
    static NO_VALUES: std::collections::BTreeMap<String, f32> = std::collections::BTreeMap::new();
    for (at, shown) in shown.iter().enumerate() {
        let layer = &shown.layer;
        let graph = shown.graph.as_ref().map(|patch| xhape_render::GraphSource {
            media: media.get(at).map_or(&[], Vec::as_slice),
            patch,
            values: match &layer.generator {
                Some(xhape_project::generator::Generator::Graph { values, .. }) => values,
                _ => &NO_VALUES,
            },
            time: xhape_render::Time {
                seconds: layer.frame as f64 / 1000.0,
                beats,
            },
        });
        let (index, width, height, pixels, alpha) = match (&shown.frame, graph) {
            (Some(frame), _) => (
                frame.index,
                frame.width,
                frame.height,
                frame_pixels(frame),
                frame.alpha,
            ),
            (None, Some(_)) => (0, composition.0, composition.1, Pixels::Rgba(&[]), true),
            (None, None) => continue,
        };
        let mut hash = DefaultHasher::new();
        (&layer.clip, index).hash(&mut hash);
        let fit = xhape_render::placement(sizing(layer.fit), (width, height), composition);
        let clip = layer.clip_transform;
        let simple = clip.scale_x == 1.0
            && clip.scale_y == 1.0
            && clip.rotation == 0.0
            && clip.anchor == [0.0; 2]
            && layer.layer_transform == Default::default()
            && layer.crop == [0.0; 4];
        let (place, projection) = if simple {
            if clip.scale == 0.0 {
                continue;
            }
            (
                xhape_render::transformed(fit, clip.scale, clip.position),
                None,
            )
        } else {
            let Some(projection) = xhape_render::Projection::new(
                fit,
                clip,
                layer.layer_transform,
                layer.crop,
                composition,
            ) else {
                continue;
            };
            (fit, Some(projection))
        };
        let time = xhape_render::Time {
            seconds: layer.elapsed.as_secs_f64(),
            beats,
        };
        let effects = xhape_render::Effects::new(&layer.effects, time);
        let graph_effects =
            xhape_render::GraphEffects::with_mix(&layer.effects, library, time, layer.effect_mix);
        let mixer = mixer_source(library, layer.mixer.as_ref(), 1.0);
        pictures.push(Picture {
            id: hash.finish(),
            width,
            height,
            pixels,
            graph,
            graph_effects,
            projection,
            place,
            opacity: layer.opacity,
            blend: blend(layer.blend),
            mixer,
            effects,
            nearest: false,
        });
        let alpha_blend = layer.blend == xhape_project::vj::Blend::Alpha;
        // Effects can leave parts of the picture clear (a zoom out, a blur's soft edge), so a
        // picture with any hides nothing below it.
        if !keep_underlay
            && alpha_blend
            && mixer.is_none()
            && layer.opacity >= 1.0
            && !alpha
            && projection.map_or_else(
                || covers(place),
                xhape_render::Projection::covers_composition,
            )
            && effects.is_identity()
            && graph_effects.is_none()
        {
            hides = true;
            break;
        }
    }
    pictures.reverse();
    (pictures, hides)
}

/// What the composition's effects of `vj` come to at `clock`, `dt` seconds after the last frame;
/// none while they are bypassed.
pub(super) fn composition_post(
    vj: &xhape_project::vj::Vj,
    clock: xhape_project::vj_modulation::Clock,
    dt: f32,
) -> xhape_render::Post {
    if vj.composition_bypass {
        return xhape_render::Post::default();
    }
    let time = xhape_render::Time {
        seconds: clock.seconds,
        beats: clock.beats,
    };
    xhape_render::Post::new(&vj.composition_effects, time, dt)
        .with_effect_graphs(&vj.composition_effects, &vj.graphs, time)
        .with_wet(vj.composition_effects_wet)
}

fn stack_effects<'a>(
    effects: &'a [xhape_project::vj::Effect],
    library: Option<&'a xhape_project::graph::Library>,
    time: xhape_render::Time,
    wet: f32,
) -> Option<xhape_render::GraphEffects<'a>> {
    let mix = (wet > 0.0 && wet < 1.0).then_some((effects.len(), [wet, 1.0]));
    xhape_render::GraphEffects::with_mix(effects, library, time, mix)
}

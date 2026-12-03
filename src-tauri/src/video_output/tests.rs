use super::menu::display_at;
use super::*;

#[test]
fn a_picture_is_shared_only_while_young_and_of_the_same_revision() {
    assert!(picture_is_fresh(FRESH / 2, 3, 3));
    assert!(!picture_is_fresh(FRESH * 2, 3, 3));
    assert!(!picture_is_fresh(FRESH / 2, 3, 4));
}

fn display(id: &str) -> Display {
    Display {
        id: id.into(),
        width: 1920,
        height: 1080,
        main: false,
    }
}

#[test]
fn display_at_should_count_from_one_in_the_order_of_the_system() {
    let list = [display("a"), display("b")];
    assert_eq!(display_at(&list, 1).map(|d| d.id.as_str()), Some("a"));
    assert_eq!(display_at(&list, 2).map(|d| d.id.as_str()), Some("b"));
    assert!(display_at(&list, 0).is_none());
    assert!(display_at(&list, 3).is_none());
}

#[test]
fn controls_should_start_off_and_flip_one_flag_at_a_time() {
    let controls = Controls::default();
    assert!(!controls.disabled.load(Ordering::Relaxed));
    assert!(!controls.card.load(Ordering::Relaxed));
    assert!(!controls.disabled.fetch_xor(true, Ordering::Relaxed));
    assert!(controls.disabled.load(Ordering::Relaxed));
    assert!(!controls.card.load(Ordering::Relaxed));
}

#[test]
fn card_caption_should_name_the_screen_and_the_window_size() {
    assert_eq!(card_caption("Main", 1920, 1080), "Main  1920 x 1080");
}
use xhape_project::playhead::Tick;
use xhape_project::vj::{Blend, Clip, Layer, Playback, Side, Trigger, Vj};
use xhape_project::{VideoFit, vj::Direction};
use xhape_render::Item;
use xhape_video::{GridPlay, Rate, Shown};

fn clip(id: &str) -> Clip {
    Clip {
        id: id.into(),
        column: Some("c1".into()),
        slot: None,
        asset: "v1".into(),
        generator: None,
        name: None,
        playback: Playback::Loop,
        trigger: Trigger::Normal,
        speed: 1.0,
        duration: xhape_project::vj::DEFAULT_DURATION,
        direction: Direction::default(),
        tempo: Default::default(),
        region: Default::default(),
        cues: Default::default(),
        fit: VideoFit::Fill,
        transform: xhape_project::vj::Transform {
            scale: 0.5,
            position: [0.1, 0.0],
            ..Default::default()
        },
        crop: [0.0; 4],
        effects: Vec::new(),
        effects_wet: 1.0,
        modulation: Default::default(),
        dashboard: Vec::new(),
    }
}

fn layer(id: &str, clips: Vec<Clip>) -> Layer {
    Layer {
        id: id.into(),
        name: None,
        global: false,
        master: 0.4,
        opacity: 0.3,
        volume: 1.0,
        blend: Blend::Add,
        mixer: None,
        source_layer: None,
        mask_layer: None,
        route_only: false,
        transition: 2.0,
        transition_effect: Default::default(),
        transition_mixer: None,
        transition_random: false,
        autopilot: Default::default(),
        crossfade: Some(Side::A),
        bypass: true,
        solo: false,
        collapsed: false,
        group: None,
        transform: Default::default(),
        effects: Vec::new(),
        effects_wet: 1.0,
        modulation: Default::default(),
        dashboard: Vec::new(),
        clips,
    }
}

fn grid() -> Vj {
    Vj {
        layers: vec![
            layer("l1", vec![clip("a"), clip("b")]),
            layer("l2", vec![clip("c")]),
        ],
        ..Default::default()
    }
}

fn shown(vj: &Vj, play: &GridPlay, tick: Tick) -> Vec<Shown> {
    let probe = |_: &str| Some((Rate::new(25, 1), 100));
    play.layers(vj, tick, &probe)
        .into_iter()
        .map(|layer| Shown {
            graph: None,
            media: Vec::new(),
            frame: Some(Arc::new(xhape_video::Frame {
                texture: None,
                index: layer.frame,
                width: 1920,
                height: 800,
                rgba: Vec::new(),
                alpha: false,
            })),
            layer,
        })
        .collect()
}

#[test]
fn preview_grid_should_keep_only_the_clip_at_full_strength() {
    let vj = preview_grid(&grid(), "a").unwrap();
    assert_eq!(vj.layers.len(), 1);
    assert_eq!(vj.layers[0].clips.len(), 1);
    assert!(!vj.layers[0].bypass && vj.layers[0].crossfade.is_none());
    assert!(preview_grid(&grid(), "nope").is_none());
}

#[test]
fn a_route_only_layer_feeds_an_empty_layer_below_it() {
    let mut vj = grid();
    for layer in &mut vj.layers {
        (layer.bypass, layer.crossfade, layer.opacity, layer.master) = (false, None, 1.0, 1.0);
        layer.transition = 0.0;
        layer.blend = Blend::Alpha;
    }
    vj.layers[0].source_layer = Some("l2".into());
    vj.layers[1].route_only = true;
    let tick = Tick::default();
    let mut play = GridPlay::default();
    play.launch(&vj, "c", tick);
    let shown = shown(&vj, &play, tick);
    let looks = looks_of(&play, &vj, tick);
    let routes = route_looks(&play, &vj);
    let drawn = routed_items(
        &shown,
        &[],
        &looks,
        &routes,
        None,
        (1920, 1080),
        (Default::default(), false),
        None,
    );
    let [
        Item::Route { index: 0, .. },
        Item::Route {
            index: 1, pictures, ..
        },
        Item::Picture(result),
    ] = &drawn[..]
    else {
        panic!("one source, one router and only the router composited");
    };
    assert!(matches!(
        pictures[0].pixels,
        xhape_render::Pixels::Routed(0)
    ));
    assert!(matches!(result.pixels, xhape_render::Pixels::Routed(1)));
}

#[test]
fn a_routed_transition_draws_the_arriving_clip_over_the_leaving_clip() {
    let mut vj = grid();
    for layer in &mut vj.layers {
        (layer.bypass, layer.crossfade, layer.opacity, layer.master) = (false, None, 1.0, 1.0);
    }
    vj.layers[0].route_only = true;
    vj.layers[0].transition_effect = Blend::Add;
    vj.layers[0].clips[1].transform.position[0] = 0.3;
    vj.layers[1].source_layer = Some("l1".into());
    let tick = |seconds| Tick {
        time: Duration::from_secs(seconds),
        beats: 0.0,
    };
    let mut play = GridPlay::default();
    play.launch(&vj, "a", tick(0));
    play.launch(&vj, "b", tick(5));
    let shown = shown(&vj, &play, tick(6));
    let looks = looks_of(&play, &vj, tick(6));
    let routes = route_looks(&play, &vj);
    let drawn = routed_items(
        &shown,
        &[],
        &looks,
        &routes,
        None,
        (1920, 1080),
        (Default::default(), false),
        None,
    );
    let Some(Item::Route {
        index: 1, pictures, ..
    }) = drawn.first()
    else {
        panic!("the source layer is evaluated before the router");
    };
    let [leaving, arriving] = &pictures[..] else {
        panic!("the source has both pictures during its transition");
    };
    assert!(leaving.place[0] < arriving.place[0]);
    assert_eq!(leaving.blend, xhape_render::Blend::Alpha);
    assert_eq!(arriving.blend, xhape_render::Blend::Add);
}

#[test]
fn preview_should_place_a_clip_as_the_output_does() {
    let size = (1920, 1080);
    let tick = Tick::default();
    let mut source = grid();
    source.layers[0].transform.scale_x = 1.5;
    source.layers[0].clips[0].transform.rotation = 90.0;
    source.layers[0].clips[0].crop[0] = 0.25;
    let mut on_air = source.clone();
    on_air.layers[0] = Layer {
        bypass: false,
        crossfade: None,
        opacity: 1.0,
        master: 1.0,
        transition: 0.0,
        blend: Blend::Alpha,
        ..on_air.layers[0].clone()
    };
    let mut play = GridPlay::default();
    play.launch(&on_air, "a", tick);
    let output = shown(&on_air, &play, tick);

    let cut = preview_grid(&source, "a").unwrap();
    let mut preview_play = GridPlay::default();
    preview_play.launch(&cut, "a", tick);
    let preview = shown(&cut, &preview_play, tick);

    assert_eq!(preview.len(), 1, "a bypassed layer still previews");
    let (p, o) = (
        &pictures(&preview, size, 0.0)[0],
        &pictures(&output, size, 0.0)[0],
    );
    assert_eq!(p.place, o.place);
    assert!(o.projection.is_some());
    assert_eq!(p.projection, o.projection);
    assert_eq!(p.opacity, 1.0);
}

#[test]
fn preview_should_start_at_the_clip_start_and_again_when_launched_again() {
    let cut = preview_grid(&grid(), "a").unwrap();
    let mut play = GridPlay::default();
    let later = Tick {
        time: Duration::from_secs(1),
        beats: 2.0,
    };
    play.launch(&cut, "a", Tick::default());
    assert!(shown(&cut, &play, later)[0].layer.frame > 0, "it plays");
    play.launch(&cut, "a", later);
    assert_eq!(shown(&cut, &play, later)[0].layer.frame, 0, "it restarts");
}

#[test]
fn items_should_mix_a_layer_and_a_transition_with_their_graphs_and_keep_what_is_below() {
    use xhape_project::vj::LayerMixer;
    let tick = Tick::default();
    let mut vj = grid();
    for layer in &mut vj.layers {
        (layer.bypass, layer.crossfade, layer.opacity, layer.master) = (false, None, 1.0, 1.0);
        layer.blend = Blend::Alpha;
    }
    vj.layers[0].transition = 2.0;
    vj.layers[0].transition_mixer = Some("builtin/wipe".into());
    let mut play = GridPlay::default();
    play.launch(&vj, "a", tick);
    play.launch(&vj, "c", tick);
    let later = Tick {
        time: Duration::from_secs(5),
        beats: 0.0,
    };
    play.launch(&vj, "b", later);
    let during = Tick {
        time: Duration::from_secs(6),
        beats: 0.0,
    };
    let library = xhape_project::graph::Library::default();
    let (media, composition) = (Vec::new(), (1920, 1080));
    let time = xhape_render::Time::default();
    let on_air = shown(&vj, &play, during);
    let looks = looks_of(&play, &vj, during);
    let drawn = items(
        &on_air,
        &media,
        &looks,
        Some(&library),
        composition,
        time,
        false,
    );
    // The transition is one group of the layer's two clips, mixed by the graph at half way, over
    // the layer above; neither clip hides what is below.
    let [Item::Group(group), Item::Picture(above)] = &drawn[..] else {
        panic!("a group and a picture, the bottom first: {}", drawn.len());
    };
    assert_eq!(group.pictures.len(), 2);
    let transition = group.transition.expect("a graph transition");
    assert_eq!(transition.patch.id, "builtin/wipe");
    assert!((transition.progress - 0.5).abs() < 1e-3);
    assert!(above.mixer.is_none());

    // A layer with its own mixer is drawn with it, with the layer's values, and hides nothing; a
    // graph that is missing leaves the layer to its blend.
    let mut vj = grid();
    for layer in &mut vj.layers {
        (layer.bypass, layer.crossfade, layer.opacity, layer.master) = (false, None, 1.0, 1.0);
        layer.transition = 0.0;
    }
    vj.layers[1].mixer = Some(LayerMixer {
        patch: "builtin/circle-reveal".into(),
        values: [("mask.a".to_owned(), 0.3)].into(),
    });
    let mut play = GridPlay::default();
    play.launch(&vj, "a", tick);
    play.launch(&vj, "c", tick);
    let on_air = shown(&vj, &play, tick);
    let looks = looks_of(&play, &vj, tick);
    let drawn = items(
        &on_air,
        &media,
        &looks,
        Some(&library),
        composition,
        time,
        false,
    );
    assert_eq!(
        drawn.len(),
        2,
        "the mixed layer does not hide the one below"
    );
    let Item::Picture(top) = &drawn[1] else {
        panic!("a picture");
    };
    let mixer = top.mixer.expect("the graph mixes it");
    assert_eq!(
        (
            mixer.patch.id.as_str(),
            mixer.values["mask.a"],
            mixer.progress
        ),
        ("builtin/circle-reveal", 0.3, 1.0)
    );
    vj.layers[1].mixer.as_mut().unwrap().patch = "missing".into();
    let on_air = shown(&vj, &play, tick);
    let drawn = items(
        &on_air,
        &media,
        &looks,
        Some(&library),
        composition,
        time,
        false,
    );
    let Item::Picture(top) = &drawn[drawn.len() - 1] else {
        panic!("a picture");
    };
    assert!(top.mixer.is_none());
}

#[test]
fn a_grid_frame_is_shared_only_while_young_and_for_the_same_revision_and_size() {
    let made = Instant::now();
    let last = SharedGrid {
        at: made,
        revision: 7,
        size: (1920, 1080),
        frame: Arc::default(),
    };
    let soon = made + SHARED_FRAME / 2;
    // Each window copies the grid for itself: the copies are different `Arc`s of one revision.
    let (a, b) = (
        Arc::new(xhape_project::vj::Vj::default()),
        Arc::new(xhape_project::vj::Vj::default()),
    );
    assert!(!Arc::ptr_eq(&a, &b));
    assert!(last.serves(7, (1920, 1080), soon));
    assert!(!last.serves(7, (1920, 1080), made + SHARED_FRAME * 2));
    assert!(!last.serves(7, (1280, 720), soon), "another size");
    assert!(!last.serves(8, (1920, 1080), soon), "another revision");
}

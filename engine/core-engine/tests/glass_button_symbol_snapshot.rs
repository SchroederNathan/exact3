//! End-to-end compiled-plan snapshot tests verifying that authored symbol typography
//! (`font-size`, `font-weight`) and paint tint (`-exact-tint-color` / inherited `color`)
//! reach the published scene snapshot on both primary (`exact_canvas_images`) and companion
//! (`project_companion_snapshot`) paths (`LLP 1053.000`, `LLP 1069.011`).

use exact_core_engine::{CoreEngine, HostInputs};
use exact_core_plan::StyleColumn as Column;
use exact_engine_api::{
    Acknowledgement, Answered, Engine, Event, Metrics, Question, StyledPlatform, Verdict, Viewport,
};
use exact_plan::Plan;
use exact_scene::{Font, Side, Snapshot, TextStyle};

struct FixedMetrics;

impl StyledPlatform for FixedMetrics {
    fn measure(&self, r: &exact_scene::text::Measurement<'_>) -> Metrics {
        let size = r.runs.first().map_or(16., |run| run.style.font_size);
        Metrics::new(size * 2., size, size * 0.8)
    }
}

fn open_app(src: &str) -> (CoreEngine, Snapshot) {
    let plan = Plan::decode(&contract::compile(src).expect("contract compiles").encode())
        .expect("plan decodes");
    let inputs = HostInputs {
        viewport: Viewport {
            width: 390.,
            height: 844.,
            font: 17.,
        },
        platform: Box::new(FixedMetrics),
        column: Column::Ios,
    };
    let mut engine = CoreEngine::new(&plan, 1, inputs).expect("engine creates");
    engine.open("/").expect("engine opens");
    let mut scene = Snapshot::default();
    present(&mut engine, &mut scene);
    (engine, scene)
}

fn present(engine: &mut CoreEngine, scene: &mut Snapshot) {
    while let Some(rev) = engine.take_revision().expect("take revision") {
        scene.apply(&rev).expect("apply revision");
        let h = rev.header;
        assert_eq!(
            engine.acknowledge(Acknowledgement::new(h.session, h.revision, h.generation)),
            Verdict::Accepted
        );
    }
}

fn find(engine: &mut CoreEngine, test_id: &str) -> u32 {
    match engine
        .sync(Question::Find {
            test_id: test_id.into(),
        })
        .expect("find")
    {
        Answered::Node(Some(id)) => id,
        other => panic!("expected node for `{test_id}`, got {other:?}"),
    }
}

#[test]
fn compiled_glass_button_symbols_emit_authored_font_weight_and_tint() {
    let src = r##"component App:
  state big = true
  action tap:
    big = !big
  view:
    column gap=12 padding=16:
      button press=tap buttonStyle="glass" aria-label="Add direct" testId="btn-direct":
        image "symbol:plus" testId="sym-direct" font-size=(big ? 24 : 18) font-weight=(big ? 600 : 400) -exact-tint-color=(big ? "#FF0000" : "#0000FF")
      button press=tap buttonStyle="glass" font-size=24 font-weight=600 color="#FF0000" aria-label="Add inherited" testId="btn-inherited":
        image "symbol:plus" testId="sym-inherited"
      button press=tap buttonStyle="glass" testId="btn-labeled":
        image "symbol:plus" testId="sym-labeled" font-size=24 font-weight=600 -exact-tint-color="light-dark(#FF0000, #00FF00)"
        text "Add" testId="lbl-plain"
      button press=tap buttonStyle="glass" aria-label="Menu" testId="btn-plain":
        image "symbol:line.3.horizontal" testId="sym-plain"
      column color="#0000FF":
        image "symbol:heart" testId="sym-standalone" -exact-tint-color="#FF0000" alt="Heart"
"##;

    let (mut engine, mut scene) = open_app(src);

    let sym_direct = find(&mut engine, "sym-direct");
    let sym_inherited = find(&mut engine, "sym-inherited");
    let sym_labeled = find(&mut engine, "sym-labeled");
    let lbl_plain = find(&mut engine, "lbl-plain");
    let sym_plain = find(&mut engine, "sym-plain");
    let sym_standalone = find(&mut engine, "sym-standalone");

    // 1. Direct authored font-size, font-weight, and -exact-tint-color on native glass button symbol.
    assert_eq!(
        scene.row::<Font>(sym_direct).map(|(r, _)| r.size),
        Some(24.0),
        "direct symbol font-size=24 must publish Font row"
    );
    let direct_style = scene
        .row::<TextStyle>(sym_direct)
        .expect("direct symbol font-weight=600 must publish TextStyle row")
        .0;
    assert_eq!(direct_style.weight, 600);
    assert_eq!(direct_style.own_weight, 1);

    // 2. Inherited font-size, font-weight, and color from native glass button onto child symbol.
    assert_eq!(
        scene.row::<Font>(sym_inherited).map(|(r, _)| r.size),
        Some(24.0),
        "inherited button font-size=24 must publish Font row on child symbol"
    );
    let inherited_style = scene
        .row::<TextStyle>(sym_inherited)
        .expect("inherited button font-weight=600 must publish TextStyle row on child symbol")
        .0;
    assert_eq!(inherited_style.weight, 600);
    assert_eq!(inherited_style.own_weight, 0);

    // 3. Icon+label button: symbol carries its own typography without leaking to plain sibling text.
    assert_eq!(
        scene.row::<Font>(sym_labeled).map(|(r, _)| r.size),
        Some(24.0)
    );
    assert_eq!(
        scene.row::<TextStyle>(sym_labeled).map(|(r, _)| r.weight),
        Some(600)
    );
    assert!(
        scene.row::<Font>(lbl_plain).is_none(),
        "sibling plain text must not inherit symbol font-size"
    );
    assert_eq!(
        scene
            .row::<TextStyle>(lbl_plain)
            .map_or(0, |(r, _)| r.weight),
        0,
        "sibling plain text must not inherit symbol font-weight"
    );

    // 4. Plain symbol without authored font-size/weight/tint emits no extra rows.
    assert!(scene.row::<Font>(sym_plain).is_none());
    assert!(scene.row::<TextStyle>(sym_plain).is_none());

    // 5. Companion snapshot (`image_sizes.rs`) reflects direct -exact-tint-color, inherited color,
    //    light-dark tint, unauthored None, and standalone lower-symbol-tint color precedence.
    let (tables, images, _, _) = engine
        .project_companion_snapshot()
        .expect("companion snapshot")
        .expect("open session");
    let img_row = |node: u32| {
        images
            .iter()
            .find(|r| r.node == node)
            .unwrap_or_else(|| panic!("missing ImageNodeRow for node {node}: {images:?}"))
    };
    assert_eq!(
        Font::of(&tables.sides)
            .get(&u64::from(sym_direct))
            .map(|(r, _)| r.size),
        Some(24.0)
    );
    assert_eq!(
        TextStyle::of(&tables.sides)
            .get(&u64::from(sym_direct))
            .map(|(r, _)| r.weight),
        Some(600)
    );

    let direct_img = img_row(sym_direct);
    assert_eq!(direct_img.kind, 2);
    assert_eq!(direct_img.source, "plus");
    assert_eq!(direct_img.tint, Some([0xFF00_00FF, 0xFF00_00FF]));

    let inherited_img = img_row(sym_inherited);
    assert_eq!(inherited_img.kind, 2);
    assert_eq!(inherited_img.source, "plus");
    assert_eq!(inherited_img.tint, Some([0xFF00_00FF, 0xFF00_00FF]));

    let labeled_img = img_row(sym_labeled);
    assert_eq!(labeled_img.kind, 2);
    assert_eq!(labeled_img.source, "plus");
    assert_eq!(labeled_img.tint, Some([0xFF00_00FF, 0x00FF_00FF]));

    let plain_img = img_row(sym_plain);
    assert_eq!(plain_img.kind, 2);
    assert_eq!(plain_img.source, "line.3.horizontal");
    assert_eq!(plain_img.tint, None);

    // Standalone symbol ignores -exact-tint-color and uses inherited `color` (#0000FF).
    let standalone_img = img_row(sym_standalone);
    assert_eq!(standalone_img.kind, 2);
    assert_eq!(standalone_img.tint, Some([0x0000_FFFF, 0x0000_FFFF]));

    #[cfg(exact_native)]
    {
        let btn_direct = find(&mut engine, "btn-direct");
        let mat = scene
            .row::<exact_scene::Material>(btn_direct)
            .expect("glass button must publish Material row")
            .0;
        assert_eq!(mat.button_style, 9);
    }

    #[cfg(exact_canvas_images)]
    {
        let (src_row, src_text) = scene
            .row::<exact_scene::ImageSource>(sym_direct)
            .expect("direct symbol ImageSource");
        assert_eq!(src_row.kind, 2);
        assert_eq!(src_text, "plus");

        let direct_style_row = scene
            .row::<exact_scene::ImageStyle>(sym_direct)
            .expect("direct symbol ImageStyle")
            .0;
        assert_eq!(
            (
                direct_style_row.tint,
                direct_style_row.light,
                direct_style_row.dark
            ),
            (1, 0xFF00_00FF, 0xFF00_00FF)
        );

        let labeled_style_row = scene
            .row::<exact_scene::ImageStyle>(sym_labeled)
            .expect("labeled symbol ImageStyle")
            .0;
        assert_eq!(
            (
                labeled_style_row.tint,
                labeled_style_row.light,
                labeled_style_row.dark
            ),
            (1, 0xFF00_00FF, 0x00FF_00FF)
        );

        let inherited_style_row = scene
            .row::<exact_scene::ImageStyle>(sym_inherited)
            .expect("inherited symbol ImageStyle")
            .0;
        assert_eq!(
            (
                inherited_style_row.tint,
                inherited_style_row.light,
                inherited_style_row.dark
            ),
            (1, 0xFF00_00FF, 0xFF00_00FF)
        );

        assert!(scene.row::<exact_scene::ImageStyle>(sym_plain).is_none());

        let standalone_style_row = scene
            .row::<exact_scene::ImageStyle>(sym_standalone)
            .expect("standalone symbol ImageStyle")
            .0;
        assert_eq!(
            (
                standalone_style_row.tint,
                standalone_style_row.light,
                standalone_style_row.dark
            ),
            (1, 0x0000_FFFF, 0x0000_FFFF)
        );
    }

    // 6. Dynamic state update re-publishes updated Font, TextStyle, and tint.
    let btn_direct = find(&mut engine, "btn-direct");
    assert_eq!(
        engine.post(Event::Press { node: btn_direct }),
        Verdict::Queued
    );
    assert_eq!(engine.run(), Verdict::Accepted);
    present(&mut engine, &mut scene);

    assert_eq!(
        scene.row::<Font>(sym_direct).map(|(r, _)| r.size),
        Some(18.0),
        "dynamic font-size update must refresh Font row"
    );
    assert_eq!(
        scene.row::<TextStyle>(sym_direct).map(|(r, _)| r.weight),
        Some(400),
        "dynamic font-weight update must refresh TextStyle row"
    );
    let (_, images_after, _, _) = engine
        .project_companion_snapshot()
        .expect("companion snapshot after press")
        .expect("open session");
    let direct_img_after = images_after
        .iter()
        .find(|r| r.node == sym_direct)
        .expect("direct image after press");
    assert_eq!(direct_img_after.tint, Some([0x0000_FFFF, 0x0000_FFFF]));
    #[cfg(exact_canvas_images)]
    {
        let updated_style = scene
            .row::<exact_scene::ImageStyle>(sym_direct)
            .expect("updated symbol ImageStyle")
            .0;
        assert_eq!(
            (updated_style.tint, updated_style.light, updated_style.dark),
            (1, 0x0000_FFFF, 0x0000_FFFF)
        );
    }
}

#![cfg(target_os = "macos")]

//! End-to-end compiled-plan snapshot tests and iOS Simulator runtime regression tests for
//! `apple/glass/GlassHost.swift` symbol image rendering inside `buttonStyle`
//! (`UIButton.Configuration`) buttons (`LLP 1053.000`, `LLP 1069.011`).

use exact_apple_tool::build::{self, Options};
use exact_core_engine::{CoreEngine, HostInputs, ImageNodeRow};
use exact_core_plan::StyleColumn as Column;
use exact_engine_api::{
    Acknowledgement, Answered, Engine, Metrics, Question, StyledPlatform, Verdict, Viewport,
};
use exact_plan::{BindingKind, Plan};
use exact_scene::{Font, Side, Snapshot, Tables, Text, TextColour, TextStyle};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

struct FixedMetrics;

impl StyledPlatform for FixedMetrics {
    fn measure(&self, r: &exact_scene::text::Measurement<'_>) -> Metrics {
        let size = r.runs.first().map_or(16., |run| run.style.font_size);
        Metrics::new(size * 2., size, size * 0.8)
    }
}

const COMPILED_GLASS_CONTRACT: &str = r##"component App:
  state count = 0
  action tap:
    count = count + 1
  view:
    column gap=12 padding=16:
      button press=tap buttonStyle="glass" aria-label="Add direct" testId="btn-direct":
        image "symbol:plus" testId="sym-direct" font-size=24 font-weight=600 -exact-tint-color="#FF0000"
      button press=tap buttonStyle="glass" font-size=24 font-weight=600 color="#FF0000" aria-label="Add inherited" testId="btn-inherited":
        image "symbol:plus" testId="sym-inherited"
      button press=tap buttonStyle="glass" testId="btn-labeled":
        image "symbol:plus" testId="sym-labeled" font-size=24 font-weight=600 -exact-tint-color="light-dark(#FF0000, #00FF00)"
        text "Add" testId="lbl-plain"
      button press=tap buttonStyle="glass" testId="btn-mixed":
        image "symbol:plus" testId="sym-mixed" -exact-tint-color="light-dark(#FF0000, #00FF00)"
        text "Add" testId="lbl-blue" color="#0000FF"
      button press=tap buttonStyle="glass" aria-label="Menu" testId="btn-plain":
        image "symbol:line.3.horizontal" testId="sym-plain"
"##;

#[derive(Serialize)]
struct ExportedNode {
    id: u32,
    parent: i64,
    children: Vec<u32>,
    flags: u32,
    button_style: u32,
    text: Option<String>,
    font: Option<f32>,
    weight: Option<u32>,
    text_colour: Option<[u32; 2]>,
    image_kind: Option<u32>,
    image_source: Option<String>,
    image_tint: Option<[u32; 2]>,
}

#[derive(Serialize)]
struct ExportedSnapshot {
    ids: BTreeMap<String, u32>,
    nodes: Vec<ExportedNode>,
}

struct CompiledGlassScene {
    tables: Tables,
    images: Vec<ImageNodeRow>,
    ids: BTreeMap<String, u32>,
    button_styles: BTreeMap<u32, u32>,
}

fn compile_and_project_glass_scene() -> CompiledGlassScene {
    let plan = Plan::decode(
        &contract::compile(COMPILED_GLASS_CONTRACT)
            .expect("contract compiles")
            .encode(),
    )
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
    while let Some(rev) = engine.take_revision().expect("take revision") {
        scene.apply(&rev).expect("apply revision");
        let h = rev.header;
        assert_eq!(
            engine.acknowledge(Acknowledgement::new(h.session, h.revision, h.generation)),
            Verdict::Accepted
        );
    }

    let test_ids = [
        "btn-direct",
        "sym-direct",
        "btn-inherited",
        "sym-inherited",
        "btn-labeled",
        "sym-labeled",
        "lbl-plain",
        "btn-mixed",
        "sym-mixed",
        "lbl-blue",
        "btn-plain",
        "sym-plain",
    ];
    let mut ids = BTreeMap::new();
    for tid in test_ids {
        let Answered::Node(Some(id)) = engine
            .sync(Question::Find {
                test_id: tid.into(),
            })
            .expect("find")
        else {
            panic!("missing node for testId `{tid}`");
        };
        ids.insert(tid.to_owned(), id);
    }

    // Read authored `buttonStyle` ordinals from the compiled Plan bindings (matching
    // `engine/core-engine/src/carried.rs::material_row` ordinal mapping).
    let mut test_id_button_styles = BTreeMap::new();
    let tid_prop = exact_schema::PropId::TestId as u16;
    let bs_prop = exact_schema::PropId::ButtonStyle as u16;
    for node in plan.nodes.iter() {
        let mut node_tid = None;
        let mut node_bs = None;
        for bid in node.bindings.iter() {
            let b = plan.binding(bid);
            if b.kind != BindingKind::Prop {
                continue;
            }
            if let Some(s) = exact_core_plan::literal_value(&plan, &b)
                .and_then(|v| v.as_str().map(str::to_owned))
            {
                if b.id == tid_prop {
                    node_tid = Some(s);
                } else if b.id == bs_prop {
                    node_bs = exact_schema::BUTTON_STYLES
                        .iter()
                        .position(|&name| name == s)
                        .map(|idx| (idx + 1) as u32);
                }
            }
        }
        if let (Some(tid), Some(bs)) = (node_tid, node_bs) {
            test_id_button_styles.insert(tid, bs);
        }
    }
    let mut button_styles = BTreeMap::new();
    for (tid, bs) in test_id_button_styles {
        if let Some(&node_id) = ids.get(&tid) {
            button_styles.insert(node_id, bs);
        }
    }

    let (tables, images, _, _) = engine
        .project_companion_snapshot()
        .expect("companion snapshot")
        .expect("open session");

    CompiledGlassScene {
        tables,
        images,
        ids,
        button_styles,
    }
}

fn export_compiled_snapshot(compiled: &CompiledGlassScene) -> ExportedSnapshot {
    let mut parent_of: BTreeMap<u32, i64> = BTreeMap::new();
    for item in &compiled.tables.items {
        parent_of.entry(item.node.node).or_insert(-1);
        for &child in &item.children {
            parent_of.insert(child, i64::from(item.node.node));
        }
    }
    let image_by_node: BTreeMap<u32, &ImageNodeRow> =
        compiled.images.iter().map(|r| (r.node, r)).collect();

    let mut nodes = Vec::with_capacity(compiled.tables.items.len());
    for item in &compiled.tables.items {
        let id = item.node.node;
        let key = u64::from(id);
        let text = Text::of(&compiled.tables.sides)
            .get(&key)
            .map(|(_, s)| s.clone());
        let font = Font::of(&compiled.tables.sides)
            .get(&key)
            .map(|(r, _)| r.size);
        let weight = TextStyle::of(&compiled.tables.sides)
            .get(&key)
            .map(|(r, _)| r.weight)
            .filter(|&w| w > 0);
        let text_colour = TextColour::of(&compiled.tables.sides)
            .get(&key)
            .map(|(r, _)| [r.light, r.dark]);
        let img = image_by_node.get(&id);
        nodes.push(ExportedNode {
            id,
            parent: *parent_of.get(&id).unwrap_or(&-1),
            children: item.children.clone(),
            flags: item.node.flags,
            button_style: *compiled.button_styles.get(&id).unwrap_or(&0),
            text,
            font,
            weight,
            text_colour,
            image_kind: img.map(|r| r.kind),
            image_source: img.map(|r| r.source.clone()),
            image_tint: img.and_then(|r| r.tint),
        });
    }

    ExportedSnapshot {
        ids: compiled.ids.clone(),
        nodes,
    }
}

struct EphemeralSimulator {
    udid: String,
    _guard: std::sync::MutexGuard<'static, ()>,
}

static SIM_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl Drop for EphemeralSimulator {
    fn drop(&mut self) {
        let _ = Command::new("xcrun")
            .args(["simctl", "shutdown", &self.udid])
            .output();
        let _ = Command::new("xcrun")
            .args(["simctl", "delete", &self.udid])
            .output();
    }
}

impl EphemeralSimulator {
    fn create_and_boot(label: &str) -> Result<Self, String> {
        let guard = SIM_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let out = Command::new("xcrun")
            .args(["simctl", "list", "runtimes", "available", "-j"])
            .output()
            .map_err(|e| format!("failed to run xcrun simctl list runtimes: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "xcrun simctl list runtimes failed: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        let json: serde_json::Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("failed to parse simctl runtimes JSON: {e}"))?;
        let runtimes = json
            .get("runtimes")
            .and_then(|v| v.as_array())
            .ok_or("simctl runtimes JSON missing `runtimes` array")?;

        let pin = exact_apple_tool::simulator::pin();
        let mut candidates: Vec<(bool, usize, String, String)> = Vec::new();
        for rt in runtimes {
            if rt.get("platform").and_then(|v| v.as_str()) != Some("iOS")
                || rt.get("isAvailable").and_then(|v| v.as_bool()) != Some(true)
            {
                continue;
            }
            let Some(rt_id) = rt.get("identifier").and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(supported) = rt.get("supportedDeviceTypes").and_then(|v| v.as_array()) else {
                continue;
            };
            let iphone_types: Vec<&str> = supported
                .iter()
                .filter(|d| d.get("productFamily").and_then(|v| v.as_str()) == Some("iPhone"))
                .filter_map(|d| d.get("identifier").and_then(|v| v.as_str()))
                .collect();
            if iphone_types.is_empty() {
                continue;
            }
            let is_pinned = rt_id == pin.runtime && iphone_types.contains(&pin.device_type);
            let chosen_dev = if is_pinned {
                pin.device_type.to_owned()
            } else {
                iphone_types
                    .iter()
                    .find(|id| id.contains("iPhone-17-Pro") || id.contains("iPhone-18-Pro"))
                    .copied()
                    .unwrap_or(iphone_types[0])
                    .to_owned()
            };
            candidates.push((is_pinned, iphone_types.len(), rt_id.to_owned(), chosen_dev));
        }

        // Prefer the pinned runtime if installed; otherwise choose the newest standard iOS
        // runtime (distinguishing general multi-device runtimes from single-device variants).
        candidates.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| (b.1 > 1).cmp(&(a.1 > 1)))
                .then_with(|| b.2.cmp(&a.2))
        });
        let (_, _, runtime_id, device_type) = candidates
            .into_iter()
            .next()
            .ok_or("no available iOS Simulator runtime with an iPhone device type")?;

        let name = format!("exact3-{label}-{}", std::process::id());
        let create = Command::new("xcrun")
            .args(["simctl", "create", &name, &device_type, &runtime_id])
            .output()
            .map_err(|e| format!("failed to run simctl create: {e}"))?;
        if !create.status.success() {
            return Err(format!(
                "simctl create failed for {device_type} on {runtime_id}: {}",
                String::from_utf8_lossy(&create.stderr)
            ));
        }
        let udid = String::from_utf8(create.stdout)
            .map_err(|e| format!("non-UTF8 UDID from simctl create: {e}"))?
            .trim()
            .to_owned();
        if udid.is_empty() {
            return Err("simctl create returned empty UDID".into());
        }

        // Wrap in Self immediately so Drop deletes the device even if boot fails.
        let sim = Self {
            udid,
            _guard: guard,
        };
        let boot = Command::new("xcrun")
            .args(["simctl", "boot", &sim.udid])
            .output()
            .map_err(|e| format!("failed to run simctl boot: {e}"))?;
        if !boot.status.success()
            && !String::from_utf8_lossy(&boot.stderr)
                .contains("Unable to boot device in current state: Booted")
        {
            return Err(format!(
                "simctl boot failed for {}: {}",
                sim.udid,
                String::from_utf8_lossy(&boot.stderr)
            ));
        }
        let ready = Command::new("xcrun")
            .args(["simctl", "bootstatus", &sim.udid, "-b"])
            .output()
            .map_err(|e| format!("failed to run simctl bootstatus: {e}"))?;
        if !ready.status.success() {
            return Err(format!(
                "simctl bootstatus failed for {}: {}",
                sim.udid,
                String::from_utf8_lossy(&ready.stderr)
            ));
        }
        Ok(sim)
    }

    fn spawn(&self, bin: &Path, args: &[&str]) -> std::process::Output {
        let mut cmd = Command::new("xcrun");
        cmd.args(["simctl", "spawn", &self.udid, bin.to_str().unwrap()]);
        cmd.args(args);
        cmd.output().expect("simctl spawn")
    }
}

fn sim_sdk() -> String {
    let out = Command::new("xcrun")
        .args(["--sdk", "iphonesimulator", "--show-sdk-path"])
        .output()
        .expect("xcrun --sdk iphonesimulator --show-sdk-path");
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn sim_target() -> String {
    let arch = std::env::consts::ARCH;
    let swift_arch = if arch == "aarch64" { "arm64" } else { "x86_64" };
    format!("{swift_arch}-apple-ios16.0-simulator")
}

fn compile_swift(files: &[&Path], defines: &[&str], out_bin: &Path) {
    let sdk = sim_sdk();
    let triple = sim_target();
    let mut args = vec![
        "swiftc".to_owned(),
        "-parse-as-library".to_owned(),
        "-sdk".to_owned(),
        sdk,
        "-target".to_owned(),
        triple,
        "-swift-version".to_owned(),
        "5".to_owned(),
    ];
    for def in defines {
        args.push("-D".to_owned());
        args.push((*def).to_owned());
    }
    for file in files {
        args.push(file.to_str().unwrap().to_owned());
    }
    args.push("-o".to_owned());
    args.push(out_bin.to_str().unwrap().to_owned());
    let out = Command::new("xcrun")
        .args(&args)
        .output()
        .expect("run swiftc");
    assert!(
        out.status.success(),
        "swiftc failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[path = "glass_button_symbol/harness.rs"]
mod harness;
use harness::{GLASS_NO_IMAGES_HARNESS, GLASS_SYMBOL_HARNESS};

#[test]
fn compiled_glass_button_symbol_snapshot_emits_typography_and_tint() {
    let compiled = compile_and_project_glass_scene();
    let exported = export_compiled_snapshot(&compiled);
    let node_by_key = |k: &str| -> &ExportedNode {
        let id = exported.ids[k];
        exported
            .nodes
            .iter()
            .find(|n| n.id == id)
            .unwrap_or_else(|| panic!("missing exported node {k} ({id})"))
    };

    assert_eq!(node_by_key("btn-direct").button_style, 9);
    let sym_direct = node_by_key("sym-direct");
    assert_eq!(sym_direct.image_kind, Some(2));
    assert_eq!(sym_direct.image_source.as_deref(), Some("plus"));
    assert_eq!(sym_direct.font, Some(24.0));
    assert_eq!(sym_direct.weight, Some(600));
    assert_eq!(sym_direct.image_tint, Some([0xFF00_00FF, 0xFF00_00FF]));

    let sym_inherited = node_by_key("sym-inherited");
    assert_eq!(sym_inherited.image_kind, Some(2));
    assert_eq!(sym_inherited.image_source.as_deref(), Some("plus"));
    assert_eq!(sym_inherited.font, Some(24.0));
    assert_eq!(sym_inherited.weight, Some(600));
    assert_eq!(sym_inherited.image_tint, Some([0xFF00_00FF, 0xFF00_00FF]));

    let sym_labeled = node_by_key("sym-labeled");
    assert_eq!(sym_labeled.font, Some(24.0));
    assert_eq!(sym_labeled.weight, Some(600));
    assert_eq!(sym_labeled.image_tint, Some([0xFF00_00FF, 0x00FF_00FF]));
    assert_eq!(node_by_key("lbl-plain").font, None);
    assert_eq!(node_by_key("lbl-plain").weight, None);

    let sym_plain = node_by_key("sym-plain");
    assert_eq!(sym_plain.image_kind, Some(2));
    assert_eq!(sym_plain.image_source.as_deref(), Some("line.3.horizontal"));
    assert_eq!(sym_plain.font, None);
    assert_eq!(sym_plain.weight, None);
    assert_eq!(sym_plain.image_tint, None);

    // Also verify GlassHost.swift compiles cleanly across flag matrices without needing a booted sim.
    let glass_src = fs::read_to_string(repo_root().join("apple/glass/GlassHost.swift")).unwrap();
    let chrome_src = fs::read_to_string(repo_root().join("apple/swift/Chrome.swift")).unwrap();
    let button_src = fs::read_to_string(repo_root().join("apple/swift/Button.swift")).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let glass_path = tmp.path().join("GlassHost.swift");
    let chrome_path = tmp.path().join("Chrome.swift");
    let button_path = tmp.path().join("Button.swift");
    let harness_path = tmp.path().join("Harness.swift");
    let no_images_harness = tmp.path().join("NoImagesHarness.swift");
    fs::write(&glass_path, &glass_src).unwrap();
    fs::write(&chrome_path, &chrome_src).unwrap();
    fs::write(&button_path, &button_src).unwrap();
    fs::write(&harness_path, GLASS_SYMBOL_HARNESS).unwrap();
    fs::write(&no_images_harness, GLASS_NO_IMAGES_HARNESS).unwrap();

    compile_swift(
        &[&glass_path, &chrome_path, &button_path, &harness_path],
        &["IMAGES", "TEXT_STYLES", "APPEARANCE", "NAV_CHROME"],
        &tmp.path().join("glass_full"),
    );
    compile_swift(
        &[&glass_path, &chrome_path, &button_path, &harness_path],
        &["IMAGES", "TEXT_STYLES", "APPEARANCE"],
        &tmp.path().join("glass_no_chrome"),
    );
    compile_swift(
        &[&glass_path, &no_images_harness],
        &["APPEARANCE"],
        &tmp.path().join("glass_no_images"),
    );
}

#[test]
#[ignore = "requires macOS iOS Simulator runtime"]
fn glass_button_populates_symbol_image_hides_child_and_cleans_up_on_simulator() {
    let compiled = compile_and_project_glass_scene();
    let exported = export_compiled_snapshot(&compiled);

    let glass_src = fs::read_to_string(repo_root().join("apple/glass/GlassHost.swift")).unwrap();
    let chrome_src = fs::read_to_string(repo_root().join("apple/swift/Chrome.swift")).unwrap();
    let button_src = fs::read_to_string(repo_root().join("apple/swift/Button.swift")).unwrap();
    let tmp = tempfile::tempdir().unwrap();

    let snapshot_json = tmp.path().join("compiled_snapshot.json");
    fs::write(
        &snapshot_json,
        serde_json::to_vec_pretty(&exported).unwrap(),
    )
    .unwrap();

    let glass_path = tmp.path().join("GlassHost.swift");
    let chrome_path = tmp.path().join("Chrome.swift");
    let button_path = tmp.path().join("Button.swift");
    let harness_path = tmp.path().join("Harness.swift");
    let bin = tmp.path().join("glass_button_symbol");
    fs::write(&glass_path, &glass_src).unwrap();
    fs::write(&chrome_path, &chrome_src).unwrap();
    fs::write(&button_path, &button_src).unwrap();
    fs::write(&harness_path, GLASS_SYMBOL_HARNESS).unwrap();

    let defines = ["IMAGES", "TEXT_STYLES", "APPEARANCE", "NAV_CHROME"];
    compile_swift(
        &[&glass_path, &chrome_path, &button_path, &harness_path],
        &defines,
        &bin,
    );

    // W1 negative control 1: skipping buttonSymbolImage in applyButtonStyle MUST fail.
    let seeded_glass = glass_src.replacen(
        "if let symbol = buttonSymbolImage(",
        "if false, let symbol = buttonSymbolImage(",
        1,
    );
    assert_ne!(
        seeded_glass, glass_src,
        "W1 buttonSymbolImage seed anchor must exist in GlassHost.swift"
    );
    let seeded_glass_path = tmp.path().join("GlassHostSeed.swift");
    let seeded_glass_bin = tmp.path().join("glass_button_symbol_seed");
    fs::write(&seeded_glass_path, &seeded_glass).unwrap();
    compile_swift(
        &[
            &seeded_glass_path,
            &chrome_path,
            &button_path,
            &harness_path,
        ],
        &defines,
        &seeded_glass_bin,
    );

    // W1 negative control 2: dropping isHiddenMaterialChildHook from Chrome.swift MUST fail.
    let seeded_chrome = chrome_src.replacen(
        "let hidden = row?.whole == 1 || isHiddenMaterialChildHook(self, id)",
        "let hidden = row?.whole == 1",
        1,
    );
    assert_ne!(
        seeded_chrome, chrome_src,
        "W1 isHiddenMaterialChildHook seed anchor must exist in Chrome.swift"
    );
    let seeded_chrome_path = tmp.path().join("ChromeSeed.swift");
    let seeded_chrome_bin = tmp.path().join("glass_button_chrome_seed");
    fs::write(&seeded_chrome_path, &seeded_chrome).unwrap();
    compile_swift(
        &[
            &glass_path,
            &seeded_chrome_path,
            &button_path,
            &harness_path,
        ],
        &defines,
        &seeded_chrome_bin,
    );

    // W1 negative control 3: reverting non-material retireEffect to retire MUST fail.
    let seeded_retire = glass_src.replacen(
        "    guard isGroup || hasMaterial else {\n      retireEffect(id, restoringTo: hostView, on: session)",
        "    guard isGroup || hasMaterial else {\n      retire(id, restoringTo: hostView, on: session)",
        1,
    );
    assert_ne!(
        seeded_retire, glass_src,
        "W1 non-material retireEffect seed anchor must exist in GlassHost.swift"
    );
    let seeded_retire_path = tmp.path().join("GlassHostRetireSeed.swift");
    let seeded_retire_bin = tmp.path().join("glass_button_retire_seed");
    fs::write(&seeded_retire_path, &seeded_retire).unwrap();
    compile_swift(
        &[
            &seeded_retire_path,
            &chrome_path,
            &button_path,
            &harness_path,
        ],
        &defines,
        &seeded_retire_bin,
    );

    // W1 negative control 4: ignoring Chrome ExactSceneCovered.whole == 1 on release MUST fail.
    let seeded_covered = glass_src.replacen(
        "return (session?.snapshot?.row(nodeId, .covered) as ExactSceneCovered?)?.whole == 1",
        "return false",
        1,
    );
    assert_ne!(
        seeded_covered, glass_src,
        "W1 isCoveredByChrome seed anchor must exist in GlassHost.swift"
    );
    let seeded_covered_path = tmp.path().join("GlassHostCoveredSeed.swift");
    let seeded_covered_bin = tmp.path().join("glass_button_covered_seed");
    fs::write(&seeded_covered_path, &seeded_covered).unwrap();
    compile_swift(
        &[
            &seeded_covered_path,
            &chrome_path,
            &button_path,
            &harness_path,
        ],
        &defines,
        &seeded_covered_bin,
    );

    let sim = EphemeralSimulator::create_and_boot("glass-button-symbol")
        .expect("iOS Simulator runtime required for ignored simulator probe");
    let snap_arg = snapshot_json.to_str().unwrap();

    let res = sim.spawn(&bin, &[snap_arg]);
    let stdout = String::from_utf8_lossy(&res.stdout);
    let stderr = String::from_utf8_lossy(&res.stderr);
    assert!(
        res.status.success() && stdout.contains("GLASS_BUTTON_SYMBOL_PASSED"),
        "GlassHost button symbol test failed:\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );

    let seeded_res = sim.spawn(&seeded_glass_bin, &[snap_arg]);
    assert!(
        !seeded_res.status.success(),
        "W1 seeded GlassHost skipping buttonSymbolImage MUST fail"
    );
    assert!(
        String::from_utf8_lossy(&seeded_res.stderr).contains("must populate configuration.image"),
        "unexpected glass seed stderr: {}",
        String::from_utf8_lossy(&seeded_res.stderr)
    );

    let seeded_chrome_res = sim.spawn(&seeded_chrome_bin, &[snap_arg]);
    assert!(
        !seeded_chrome_res.status.success(),
        "W1 seeded Chrome.swift omitting isHiddenMaterialChildHook MUST fail"
    );
    assert!(
        String::from_utf8_lossy(&seeded_chrome_res.stderr).contains(
            "Chrome.applyNavigationChrome coverage must keep glass button symbol child hidden"
        ),
        "unexpected chrome seed stderr: {}",
        String::from_utf8_lossy(&seeded_chrome_res.stderr)
    );

    let seeded_retire_res = sim.spawn(&seeded_retire_bin, &[snap_arg]);
    assert!(
        !seeded_retire_res.status.success(),
        "W1 seeded GlassHost calling retire() on non-material child MUST fail"
    );
    assert!(
        String::from_utf8_lossy(&seeded_retire_res.stderr).contains(
            "owned child symbol with non-material ExactSceneMaterial row must stay hidden"
        ),
        "unexpected retire seed stderr: {}",
        String::from_utf8_lossy(&seeded_retire_res.stderr)
    );

    let seeded_covered_res = sim.spawn(&seeded_covered_bin, &[snap_arg]);
    assert!(
        !seeded_covered_res.status.success(),
        "W1 seeded GlassHost ignoring ExactSceneCovered.whole == 1 MUST fail"
    );
    assert!(
        String::from_utf8_lossy(&seeded_covered_res.stderr)
            .contains("releasing a Chrome-covered child symbol must keep isHidden = true"),
        "unexpected covered seed stderr: {}",
        String::from_utf8_lossy(&seeded_covered_res.stderr)
    );
}

fn compile_contract(name: &str, source: &str) -> exact_apple_tool::Result<()> {
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let app_dir = tmp.path().join(name);
    fs::create_dir_all(&app_dir).map_err(|e| e.to_string())?;
    let contract_path = app_dir.join("app.contract");
    fs::write(&contract_path, source).map_err(|e| e.to_string())?;
    build::compile_app_from(
        Options {
            simulator: true,
            development: false,
            reference: false,
        },
        name,
        &contract_path,
    )
}

#[test]
fn ios_glass_button_with_symbol_and_without_images_compile() {
    compile_contract(
        "glass-symbol-icon-and-title",
        r##"component App:
  state count = 0
  action tap:
    count = count + 1
  view:
    column gap=12 padding=16:
      button press=tap buttonStyle="glass" aria-label="Menu":
        image "symbol:line.3.horizontal"
      button press=tap buttonStyle="glass" aria-label="Add direct":
        image "symbol:plus" font-size=24 font-weight=600 -exact-tint-color="#FF0000"
      button press=tap buttonStyle="bordered":
        image "symbol:plus" font-size=20 font-weight=600 -exact-tint-color="light-dark(#FF0000, #00FF00)"
        text "Add"
"##,
    )
    .expect("glass button with symbol image child must compile for iOS");

    compile_contract(
        "glass-text-only-no-images",
        r##"component App:
  state count = 0
  action tap:
    count = count + 1
  view:
    column gap=12 padding=16:
      button press=tap buttonStyle="glass":
        text "Click"
"##,
    )
    .expect("glass button without any <image> must compile for iOS without IMAGES");

    compile_contract(
        "glass-symbol-with-nav-chrome",
        r##"routes nav:
  home "/"
  detail "/detail"

component App:
  state count = 0
  action tap:
    count = count + 1
  action navigate(url: string):
    nav = go(nav, url)
  view:
    main display="flex" flex-direction="column" width="100%" height="100%" navigationKey=`${top(nav).id}` navigationBack="back" navigate=navigate:
      column navigationKey=`${top(nav).id}` navigationBar="auto" width="100%" height="100%" gap=12 padding=16:
        text top(nav).name role="heading" aria-level=1
        button press=tap buttonStyle="glass" aria-label="Menu":
          image "symbol:line.3.horizontal"
"##,
    )
    .expect("routed app combining Chrome.swift, GlassHost.swift, and symbol images must compile");
}

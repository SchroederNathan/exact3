use super::{compile, digest, lower, refused, sha, svg};
use exact_kernel_style::PropId;
use exact_plan::BindingKind;

#[test]
fn incompatible_replacements_keep_the_legacy_plan() {
    // These are the legacy digests for spellings whose semantics remain distinct.
    let legacy = [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "23357a171d4dbec6f09ec95c7648ca636d90cf4eca2bf513f9d41e38240ace0c",
        ),
        (
            "image \"/icon.png\" accent-color=\"red\"",
            "85dd4b7bcd8019e4cf35b96761b370c793d5238e0fd6f28a8fe85ec232136239",
        ),
        (
            "image \"/icon.png\" accent-color=\"auto\"",
            "8b8138e39fd2ca8bec4374b44ac7aa6d496d9e0c811ce979bfd1bb887414234b",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "f796d6f0399c627a81ab61d3b31e12e3e0698aaf4b5466d9fa2a1ea961c66738",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "07768671ee8194e581c9d455abfe0014b56f772ac3e741ed48d15e9db0668cea",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "7a5d8cba1002f835c49a897dad81321962c2b82d487005a7e3bdbf9cecda1d91",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "f60fe8eff90d20d8f07da8d7a09c2aa8ac52119f17232c93fef64e9415395335",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "18df459ddd31e39a5878bb090640f6baf23ebb7ea53b636a994c6bd22923312a",
        ),
    ];
    for mapped in [false, true] {
        let outcomes: Vec<_> = legacy
            .iter()
            .filter_map(|(view, expected)| match lower(view, mapped) {
                Ok(plan) if sha(&plan) == *expected => None,
                Ok(plan) => Some(format!("{view}: {} != {expected}", sha(&plan))),
                Err(errors) => Some(format!("{view}: {errors:?}")),
            })
            .collect();
        assert!(outcomes.is_empty(), "{}", outcomes.join("\n"));
        refused(
            "button \"OK\" -exact-press-opacity-to=0.5",
            "`:active`",
            mapped,
        );
    }
}

#[test]
fn grouped_list_requires_list_style_directly() {
    for style in ["inset-grouped", "grouped", "plain"] {
        let view = format!("list listStyle=\"{style}\"");
        for mapped in [false, true] {
            let plan = lower(&view, mapped).unwrap();
            let row = plan
                .nodes
                .iter()
                .flat_map(|node| node.bindings.iter())
                .map(|id| plan.binding(id))
                .find(|row| row.kind == BindingKind::Prop && row.id == PropId::ListStyle as u16)
                .unwrap();
            assert!(row.written, "{view}");
        }
    }
}

#[test]
fn proposed_replacements_select_different_bindings() {
    for (old, new) in [
        (
            "image \"/icon.png\" -exact-tint-color=\"red\"",
            "image \"/icon.png\" accent-color=\"red\"",
        ),
        (
            "image \"symbol:add\" -exact-tint-color=\"red\"",
            "image \"symbol:add\" color=\"red\"",
        ),
        (
            "button \"OK\" -exact-tint-color=\"red\"",
            "button \"OK\" accent-color=\"red\"",
        ),
        (
            "svg width=32 height=32 -exact-tint-color=\"red\"",
            "svg width=32 height=32 color=\"red\"",
        ),
        (
            "button \"OK\" appearance=\"none\" -exact-press-opacity=0.5",
            "button \"OK\" appearance=\"none\"\n      :active\n        opacity=0.5",
        ),
        (
            "video \"/clip.mp4\" preventsDisplaySleepDuringVideoPlayback=true",
            "video \"/clip.mp4\" wakelock=\"screen\"",
        ),
    ] {
        for mapped in [false, true] {
            assert_ne!(digest(old, mapped), digest(new, mapped), "{old}\n{new}");
        }
    }
}

#[test]
fn tint_keeps_motion_and_the_shared_and_disabled_values() {
    let source = r#"keyframes Tint
  from -exact-tint-color="red"
  to -exact-tint-color="blue"

style Ink
  -exact-tint-color="red"

component App
  state muted = true
  view
    image "/icon.png" class=Ink disabled=muted transition="-exact-tint-color 1s" animation="Tint 1s"
      :disabled
        -exact-tint-color="gray"
"#;
    for mapped in [false, true] {
        assert_eq!(
            sha(&compile(source, mapped).unwrap()),
            "b0b10ab90285f010095dd99d28d4b5b7aba258ba9d13771674b6759d0f6ead4a",
        );
    }
}

#[test]
fn svg_names_keep_their_legacy_rows_elsewhere() {
    let text = [
        (
            "feRadius",
            "695861c361f9768b2969967fb4d40fc6c3e2c66718fa5e435c02b51626f46bcc",
        ),
        (
            "feOrder",
            "5794e9a9ff6bc13f9cb4a51f8100404603392266852178dddc70088b0ca2070b",
        ),
        (
            "textX",
            "dd221c3ded28567fe49360c8e0343ccdb725dc5b21ebc79b9d0c01bf36c58ff9",
        ),
        (
            "textY",
            "37ad43369905bc7d22ccd60f675db3fa15cfd00e10f89d0530d5f7bc394319cc",
        ),
        (
            "textDx",
            "0315d586e130657a1841238ebfaa4f91fc02318c6b328aa5b7aa346183662c3b",
        ),
        (
            "textDy",
            "a9ff032c58e922e8933d3c965dea7f221e2c87bdbecfb5d2d581cdf8350644c5",
        ),
    ];
    let lights = [
        (
            "lightX",
            "b9ded55c9287a70863ed7b3cfef283fcfe87d68004473b97d5217b6e86b81e4c",
        ),
        (
            "lightY",
            "2f7a72f791def6670463a7177fb3c555d1bd92c63310cc49f96e50f2cbf42e54",
        ),
        (
            "lightZ",
            "d7fed07978abf57b471b97554f1c6f8f5c5c5a53b958ef60e72ec5d2e5ce6ca2",
        ),
    ];
    for mapped in [false, true] {
        for (old, prior) in text {
            assert_eq!(
                digest(&format!("text \"Words\" {old}=\"2\""), mapped),
                prior,
                "{old}"
            );
        }
        for (old, prior) in lights {
            assert_eq!(digest(&svg("feOffset", old, "2"), mapped), prior, "{old}");
        }
    }
}

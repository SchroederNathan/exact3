use super::{admit, compile};

#[test]
fn display_empty_guards_require_closed_keywords() {
    let source = r#"component App:
  state query = " "
  action edit(value: string):
    query = value
  view:
    view display=(query.trim().isEmpty() ? "flex" : "none")
"#;
    for seed in [
        source.replace(r#""none""#, r#""grid""#),
        source.replace(r#""none""#, "query"),
        source.replace(r#""none""#, "query.trim()"),
        source.replace("isEmpty()", r#"toLowerCase() == "x""#),
    ] {
        let gaps = admit(&compile(&seed)).unwrap().missing;
        assert_eq!(
            gaps.get("style-binding.computed"),
            Some(&1),
            "{seed}: {gaps:?}"
        );
    }
    for guard in [
        r#"query.trim() == """#,
        "query.isEmpty()",
        "query.trim().isEmpty()",
        r#"query.trim().endsWith("x")"#,
    ] {
        let plan = compile(&source.replace("query.trim().isEmpty()", guard));
        assert_eq!(admit(&plan).unwrap().missing, Default::default(), "{guard}");
        assert_eq!(
            exact_core_plan::guard_calls(&plan),
            exact_core_plan::GUARD_CALLS
        );
    }
}

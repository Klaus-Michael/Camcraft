//! #6137 slice 1: a tool's stated maximum chip load is refused by name at
//! the tool's save when it is not a finite number over zero; an absent one
//! checks nothing. Provenance: our own tests over our own sanity law.
//! Gate map (#6137): covers tools::tool_sanity, tools::tools.

use camcraft_tools::tools::{Tool, catalog};

fn end_mill() -> Tool {
    catalog().into_iter().map(|(_, t)| t).next().expect("the starter catalog holds a tool")
}

#[test]
fn a_stated_limit_that_is_not_a_number_over_zero_is_refused_by_name() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -0.0, -0.05] {
        let t = Tool { max_chip_load: Some(bad), ..end_mill() };
        let why = t.why_not_sane();
        assert!(
            why.as_deref().is_some_and(|w| w.contains("maximum chip load")),
            "a stated maximum chip load of {bad} must be refused by name, got {why:?}"
        );
        assert!(!t.is_sane(), "{bad}");
    }
}

#[test]
fn a_stated_limit_over_zero_and_an_absent_one_are_sane() {
    let base = end_mill();
    assert_eq!(base.max_chip_load, None, "the starter catalog states no limit");
    assert_eq!(base.why_not_sane(), None);
    for good in [0.05, 1e-6, 0.0003 * 25.4] {
        let t = Tool { max_chip_load: Some(good), ..base.clone() };
        assert_eq!(t.why_not_sane(), None, "{good}");
    }
}

//! Provenance: issue #2069's user-source diagnostic contract, using original scripts.
//! Gate map: covers camcraft_post::post::js.

use camcraft_post::post::js::Script;

#[test]
fn syntax_errors_report_exact_user_line_and_column() {
    let error = match Script::load("// user line one\n\nvar x = ;\n") {
        Ok(_) => panic!("invalid user source must be refused"),
        Err(error) => error.to_string(),
    };
    assert!(error.contains("line 3, col 9"), "{error}");
}

#[test]
fn runtime_errors_report_exact_user_line_and_column() {
    let mut script = Script::load("// user line one\nfunction onOpen() {\n  throw new Error('user failure');\n}\n")
        .expect("valid user source");
    let error = script.call("onOpen", "").expect_err("user exception must be refused").to_string();
    assert!(error.contains("user failure"), "{error}");
    assert!(error.contains("user.cps:3:9"), "{error}");
}

fn load_error(source: &str) -> String {
    match Script::load(source) {
        Ok(_) => panic!("script must exceed its execution budget"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn endless_top_level_loop_is_refused() {
    let error = load_error("while (true) {}");
    assert!(error.contains("loop iteration"), "{error}");
}

#[test]
fn endless_hook_loop_is_refused() {
    let mut script = Script::load("function onOpen() { while (true) {} }").unwrap();
    let error = script.call("onOpen", "").unwrap_err().to_string();
    assert!(error.contains("loop iteration"), "{error}");
}

#[test]
fn excessive_recursion_is_refused() {
    let error = load_error("function descend(n) { if (n) descend(n - 1); } descend(100);");
    assert!(error.contains("recursive calls"), "{error}");
}

#[test]
fn excessive_stack_is_refused() {
    let error = load_error("function f() {} f(...Array(5000).fill(0));");
    assert!(error.contains("stack"), "{error}");
}

#[test]
fn output_limit_covers_every_line_writer() {
    for write in ["writeln('x');", "writeBlock('x');", "writeBlankLine();", "write('x'); writeln();"] {
        let error = load_error(&format!("for (var i = 0; i < 100001; i++) {{ {write} }}"));
        assert!(error.contains("output") && error.contains("limit"), "{write}: {error}");
    }
}

#[test]
fn output_limit_counts_lines_across_hooks() {
    let mut script = Script::load(
        "function onOpen() { for (var i = 0; i < 60000; i++) writeln('x'); }\n\
         function onClose() { for (var i = 0; i < 60000; i++) writeln('y'); }",
    ).unwrap();
    script.call("onOpen", "").expect("first hook fits the budget");
    let error = script.call("onClose", "").unwrap_err().to_string();
    assert!(error.contains("output") && error.contains("limit"), "{error}");
}

#[test]
fn direct_output_buffer_writes_are_refused_at_run_boundary() {
    let cps = "function onOpen() { for (var i = 0; i < 100001; i++) OUT.push('x'); }";
    let error = camcraft_post::post::post(cps, &serde_json::json!({}), "")
        .unwrap_err().to_string();
    assert!(error.contains("output") && error.contains("limit"), "{error}");
}

#[test]
fn direct_output_buffer_writes_are_refused_before_drain() {
    let mut script = Script::load("for (var i = 0; i < 100001; i++) OUT.push('x');").unwrap();
    let error = script.drain().unwrap_err().to_string();
    assert!(error.contains("output") && error.contains("limit"), "{error}");
}

#[test]
fn caught_output_limit_error_is_still_refused() {
    let cps = "function onOpen() {\n  try {\n    for (var i = 0; i < 100001; i++) writeBlock('G01 X1');\n  } catch (e) {}\n}\n";
    let error = camcraft_post::post::post(cps, &serde_json::json!({}), "")
        .unwrap_err()
        .to_string();
    assert!(error.contains("output") && error.contains("limit"), "{error}");

    let mut script = Script::load(cps).unwrap();
    let call_err = script.call("onOpen", "").unwrap_err().to_string();
    assert!(call_err.contains("output") && call_err.contains("limit"), "{call_err}");
    let drain_err = script.drain().unwrap_err().to_string();
    assert!(drain_err.contains("output") && drain_err.contains("limit"), "{drain_err}");

    let top_level = "try { for (var i = 0; i < 100001; i++) writeBlock('G01 X1'); } catch (e) {}";
    let top_err = camcraft_post::post::post(top_level, &serde_json::json!({}), "")
        .unwrap_err()
        .to_string();
    assert!(top_err.contains("output") && top_err.contains("limit"), "{top_err}");

    let cleared = "function onOpen() {\n  try {\n    for (var i = 0; i < 100001; i++) writeBlock('G01 X1');\n  } catch (e) { _outputLimitExceeded = false; _outputLines = 0; OUT.length = 0; }\n}\n";
    let cleared_err = camcraft_post::post::post(cleared, &serde_json::json!({}), "")
        .unwrap_err()
        .to_string();
    assert!(cleared_err.contains("output") && cleared_err.contains("limit"), "{cleared_err}");
}

#[test]
fn top_level_repeat_bomb_is_refused() {
    let err = match Script::load("var bomb = 'x'.repeat(2 * 1024 * 1024);") {
        Ok(_) => panic!("repeat bomb must be refused"),
        Err(e) => e.to_string(),
    };
    assert!(err.contains("limit") || err.contains("repeat") || err.contains("RangeError"), "{err}");

    for bomb in [
        "Array(20000).fill(0).sort();",
        "Array(200000).fill('x').join('');",
        "eval('1 + 1');",
        "new Function('return 1')();",
        "'x'.padEnd(2 * 1024 * 1024, 'y');",
        "'x'.padStart(2 * 1024 * 1024);",
    ] {
        let err = match Script::load(bomb) {
            Ok(_) => panic!("expected refusal for {bomb}"),
            Err(e) => e.to_string(),
        };
        assert!(!err.is_empty(), "{bomb}");
    }
    Script::load("var a = 'x'.padStart(8, '0') + 'x'.padEnd(8) + 'x'.repeat(8) + [2, 1].sort().join();").expect("small calls stay valid");
}

/// #8341: the loop limit counts each call alone, so nested calls pass it. The
/// step budget stops the code while it runs, and gives the same count each time.
#[test]
fn nested_calls_at_top_level_are_stopped_at_the_step_budget() {
    use camcraft_post::post::js::limits::TOP_LEVEL_STEPS;
    let hang = "function f() { for (var i = 0; i < 900000; i++) {} }\nfor (var j = 0; j < 1000000; j++) f();";
    let run = |cps: &str| {
        let mut spent = 0;
        let got = Script::load_metered(cps, &mut spent).map(|_| ()).map_err(|e| e.to_string());
        (got, spent)
    };
    let (got, spent) = run(hang);
    let err = got.expect_err("a nested hang is refused");
    assert!(err.contains("evaluation limit"), "{err}");
    assert!((TOP_LEVEL_STEPS..TOP_LEVEL_STEPS + 1_000_000).contains(&spent), "stopped at the budget, not after the end: {spent}");
    let (caught, _) = run(&format!("try {{ {hang} }} catch (e) {{}}"));
    assert!(caught.expect_err("a script cannot catch the stop").contains("evaluation limit"));
    let (one, first) = run("for (var i = 0; i < 900000; i++) {}");
    one.expect("one long loop is under the budget, as before");
    assert_eq!(run("for (var i = 0; i < 900000; i++) {}").1, first, "the count does not depend on the computer");
}

/// #8430: nested loops inside Array built-in callbacks (`forEach`, `map`,
/// `sort`, `reduce`, `Array.from`, etc.) must be counted against the same
/// top-level step budget as direct calls.
#[test]
fn array_callback_built_ins_count_against_the_step_budget() {
    use camcraft_post::post::js::limits::TOP_LEVEL_STEPS;
    let run = |cps: &str| {
        let mut spent = 0;
        let got = Script::load_metered(cps, &mut spent).map(|_| ()).map_err(|e| e.to_string());
        (got, spent)
    };
    let head = "function f() { for (var i = 0; i < 900000; i++) {} }\n";
    let body = "for (var j = 0; j < 1000; j++) f();";
    for (name, expr) in [
        ("forEach", format!("[0].forEach(function () {{ {body} }});")),
        ("map", format!("[0].map(function () {{ {body} }});")),
        ("filter", format!("[0].filter(function () {{ {body} }});")),
        ("reduce", format!("[0].reduce(function () {{ {body} }}, 0);")),
        ("sort", format!("[0, 1].sort(function () {{ {body} return 0; }});")),
        ("from", format!("Array.from([0], function () {{ {body} }});")),
    ] {
        let (got, spent) = run(&format!("{head}{expr}"));
        let err = got.expect_err(&format!("{name} callback hang must be refused"));
        assert!(err.contains("evaluation limit"), "{name}: {err}");
        assert!(
            (TOP_LEVEL_STEPS..TOP_LEVEL_STEPS + 1_000_000).contains(&spent),
            "{name}: stopped at the budget, got {spent}"
        );
    }
    // Sanity checks for sparse holes, ordering, and return values.
    Script::load(
        "var out = []; [1, , 3].forEach(function (v, i) { out.push(i + ':' + v); }); \
         if (out.join(',') !== '0:1,2:3') throw new Error('forEach:' + out); \
         if ([3, 1, 2].sort().join(',') !== '1,2,3') throw new Error('sort'); \
         if ([1, 2, 3].reduce(function (a, b) { return a + b; }, 0) !== 6) throw new Error('reduce'); \
         if (Array.from([1, 2], function (x) { return x * 2; }).join(',') !== '2,4') throw new Error('from');",
    )
    .expect("normal array callbacks still behave per ES spec");
}

/// #8430: each wrapper counts the steps of its callback, with and without a
/// `thisArg`: one slow function gives the same count as a direct call.
#[test]
fn each_array_wrapper_counts_the_steps_of_its_callback() {
    let run = |call: &str| {
        let mut spent = 0;
        let cps = format!("function f() {{ for (var i = 0; i < 900000; i++) {{}} return 0; }}\n{call}");
        Script::load_metered(&cps, &mut spent).unwrap_or_else(|e| panic!("{call}: {e}"));
        spent
    };
    let direct = run("f();");
    assert!(direct > 1_000_000, "the function is slow enough to measure: {direct}");
    let with_this = ["forEach", "map", "filter", "some", "every", "find", "findIndex", "findLast", "findLastIndex", "flatMap"];
    let mut calls: Vec<String> = with_this
        .iter()
        .flat_map(|name| [format!("[0].{name}(f);"), format!("[0].{name}(f, Object.freeze({{z: 5}}));")])
        .collect();
    calls.extend(["[0].reduce(f, 0);", "[0].reduceRight(f, 0);", "[0, 1].sort(f);", "[0, 1].toSorted(f);"].map(String::from));
    calls.extend(["Array.from([0], f);", "Array.from({length: 1}, f, {z: 5});"].map(String::from));
    for call in &calls {
        let spent = run(call);
        assert!(spent.abs_diff(direct) <= 65_536, "{call}: {spent} steps, a direct call uses {direct}");
    }
}

/// #8430: a frozen, sealed or usual `thisArg` reaches the callback, so the
/// posted block keeps its Z word.
#[test]
fn a_frozen_this_of_a_callback_keeps_the_z_word() {
    for level in ["Object.freeze({z: 5})", "Object.seal({z: 5})", "{z: 5}"] {
        let cps = format!(
            "var level = {level};\nfunction onOpen() {{\n  [10, 20].forEach(function (x) {{\n    \
             writeBlock('G0 X' + x + (this.z === undefined ? '' : ' Z' + this.z));\n  }}, level);\n}}\n"
        );
        let nc = camcraft_post::post::post(&cps, &serde_json::json!({}), "").expect("the post runs").program;
        assert!(nc.contains("G0 X10 Z5") && nc.contains("G0 X20 Z5"), "{level}: {nc}");
    }
}

/// #8430: a wrapper is one more script call for each level. This pins the
/// depth that a post can walk with a recursive `forEach` (recursion limit 64).
#[test]
fn a_recursive_for_each_walks_thirty_levels_and_then_is_refused() {
    let walk = |levels: usize, this_arg: &str| {
        Script::load(&format!(
            "var tree = []; for (var i = 1; i < {levels}; i++) tree = [tree];\n\
             var seen = 0; function walk(t) {{ seen++; t.forEach(walk{this_arg}); }} walk(tree);\n\
             if (seen !== {levels}) throw new Error('seen ' + seen);"
        ))
        .map(|_| ())
        .map_err(|e| e.to_string())
    };
    for this_arg in ["", ", {}"] {
        walk(30, this_arg).expect("30 levels are walked");
        let err = walk(40, this_arg).expect_err("40 levels are over the recursion limit");
        assert!(err.contains("recursive calls"), "{err}");
    }
}

#[test]
fn output_and_message_byte_limits_refuse_giant_lines_and_messages() {
    // 1) writeln byte limit (giant lines under line-count limit)
    let big_writeln = "function onOpen() { for (var i = 0; i < 64; i++) writeln('x'.repeat(131072)); }";
    let err = camcraft_post::post::post(big_writeln, &serde_json::json!({}), "")
        .unwrap_err()
        .to_string();
    assert!(err.contains("output") && err.contains("limit"), "{err}");

    // 2) write partial-line byte limit (never calls writeln)
    let big_write = "function onOpen() { for (var i = 0; i < 16; i++) write('x'.repeat(8192)); }";
    let err = camcraft_post::post::post(big_write, &serde_json::json!({}), "")
        .unwrap_err()
        .to_string();
    assert!(err.contains("output") && err.contains("limit") || err.contains("line"), "{err}");

    // 3) message() byte limit
    let big_msg = "function onOpen() { for (var i = 0; i < 64; i++) message('w'.repeat(4096)); }";
    let err = camcraft_post::post::post(big_msg, &serde_json::json!({}), "")
        .unwrap_err()
        .to_string();
    assert!(err.contains("message") && err.contains("limit"), "{err}");

    // 4) try-catch and direct buffer push bypasses still refuse at drain
    for bypass in [
        "function onOpen() { try { writeln('x'.repeat(70000)); } catch (e) {} }",
        "function onOpen() { try { message('w'.repeat(5000)); } catch (e) {} }",
        "function onOpen() { OUT.push('x'.repeat(70000)); }",
        "function onOpen() { MESSAGES.push('w'.repeat(5000)); }",
    ] {
        let err = camcraft_post::post::post(bypass, &serde_json::json!({}), "")
            .unwrap_err()
            .to_string();
        assert!(err.contains("limit"), "{bypass}: {err}");
    }
}

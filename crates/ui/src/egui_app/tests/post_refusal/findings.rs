//! #5859 I3 in the shell: the refused post's notice is made from the
//! findings that the post carries, in the window and from the post job.
//! Provenance: our own tests over our own shell and seed document.

use super::*;
use camcraft_app::commands::{CreateOperation, GenerateOperation};

/// An operation name with the separator and the count words of the reason.
const HOSTILE: &str = "Slot; 2 warning(s): A";

/// A warning of the post script with the separator in it.
const SCRIPT: &str = "custom: check the clamp; then post again";

/// The seed with its deep contour made again under [`HOSTILE`], in place of
/// its own, posted by a script that adds [`SCRIPT`].
fn refused_with_a_script_warning() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    let st = &mut h.state_mut().state;
    let seed = model::find_by_name(&st.world, "Contour1").expect("the seed's op");
    let op = model::operation_of(&st.world, &seed).expect("op");
    st.pending.push_back(CommandKind::DeleteByName("Contour1".into()));
    st.drain_actions();
    let again = CreateOperation::new(&st.world, HOSTILE, &op.tool, op.src.clone(), op.params.clone()).expect("create");
    st.history.execute(&st.world, again);
    let made = GenerateOperation::new(&st.world, HOSTILE).expect("generate");
    st.history.execute(&st.world, made);
    let script = std::env::temp_dir().join(format!("camcraft-refusal-script-{}.cps", std::process::id()));
    let fanuc = camcraft_app::posting::builtin_post_text("Fanuc").expect("Fanuc");
    let warns = format!("{fanuc}\nvar shippedClose = onClose;\nonClose = function () {{ shippedClose(); message(\"{SCRIPT}\"); }};\n");
    std::fs::write(&script, warns).expect("script");
    let post = camcraft_app::schema::PostRef::File(script.to_string_lossy().into_owned());
    st.history.execute(&st.world, camcraft_app::commands::SelectPost::new(&st.world, post).expect("the script runs"));
    st.doc_version += 1;
    h.run();
    h
}

#[test]
fn a_script_warning_with_the_separator_keeps_the_cause_and_the_groups_from_the_window_and_the_job() {
    let mut said = Vec::new();
    for background in [false, true] {
        let mut h = refused_with_a_script_warning();
        let path = program_path(&format!("hostile-{background}"));
        let st = &mut h.state_mut().state;
        st.post_jobs.background = background;
        st.pending.push_back(CommandKind::PostProgramFile(path.clone()));
        st.drain_actions();
        assert_eq!(st.post_jobs.busy(), background, "where the post runs");
        st.settle();
        h.run();
        assert!(!path.exists(), "a refused post writes nothing");
        let (words, _) = toast(&h).expect("a refused post shows its toast");
        let cause = format!("Post refused: {HOSTILE}: the 15 mm flute is too short for a cut 32 mm below the stock top.");
        assert!(words.starts_with(&cause), "the toast names the cause: {words}");
        open_details(&mut h);
        for group in [
            "shank/holder collides with the part or an island on moves 48-58, 63-73, 78-88, 93-103 (44 moves, 88 findings)",
            "tool meets the part on rapid move 59 \u{2014} moves 59, 74, 89, 104 (4 moves)",
        ] {
            assert!(h.query_by_label(&format!("{HOSTILE}: {group}")).is_some(), "{group}");
        }
        // #8341: marked as the post's reason marks a script's text.
        let shown = format!("[script message] {SCRIPT}");
        assert!(h.query_by_label(&shown).is_some(), "the script's warning is one whole line");
        let refusal = h.state().state.post_refusal.as_ref().expect("the refusal stands");
        said.push(refusal.reason.clone());
    }
    assert!(said[0].starts_with("post blocked - "), "{}", said[0]);
    assert_eq!(said[0], said[1], "the same reason from the window and the job");
    let _ = std::fs::remove_file(std::env::temp_dir().join(format!("camcraft-refusal-script-{}.cps", std::process::id())));
}

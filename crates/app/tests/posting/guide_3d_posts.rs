//! #7769: the bundled 3D guide posts. The program gate refuses a column
//! more than its verdict tolerance into the model. This pins the shipped
//! project, not a reduced fixture. Provenance: CamCraft's own
//! `examples/guide-3d.camproj` and `camcraft-cli process`.

#[test]
fn guide_3d_posts_an_nc_program() {
    let proj = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/guide-3d.camproj");
    assert!(proj.is_file(), "missing {}", proj.display());
    let out = std::env::temp_dir().join(format!("guide-3d-7769-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let code = camcraft_app::cli::run(&[
        "process".to_string(),
        proj.display().to_string(),
        "-o".to_string(),
        out.display().to_string(),
    ]);
    assert_eq!(code, 0, "examples/guide-3d.camproj must post an NC program");
    let bytes = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
    assert!(bytes > 1000, "posted program was {bytes} bytes");
    let _ = std::fs::remove_file(&out);
}

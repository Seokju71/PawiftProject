use std::fs;
use std::process::Command;

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

#[test]
fn build_manifest_is_written_only_on_success_and_maps_fpc_errors() {
    let dir = std::env::temp_dir().join(format!("pawift_cache_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("main.sw");
    fs::write(&src, "module main;\nfunc main() -> i32 {\n  return 0;\n}\n").unwrap();

    let out = Command::new(pawift_bin())
        .args(["build", src.to_str().unwrap(), "--release"])
        .output()
        .expect("build 1");
    assert!(
        out.status.success(),
        "initial build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let manifest_path = dir.join(".pawift").join("build-manifest");
    let manifest1 = fs::read_to_string(&manifest_path).expect("manifest written");
    assert!(manifest1.contains("pawift="));
    assert!(manifest1.contains("unit=main|"));

    // Break the generated Pascal via @pas; the build must fail, map the error to
    // the .sw file, and leave the previous manifest untouched.
    fs::write(
        &src,
        "module main;\nfunc main() -> i32 {\n  @pas {\n    x := ;\n  }\n  return 0;\n}\n",
    )
    .unwrap();
    let bad = Command::new(pawift_bin())
        .args(["build", src.to_str().unwrap(), "--release"])
        .output()
        .expect("build 2");
    assert!(!bad.status.success());
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(
        stderr.contains("main.sw:4:"),
        "expected structured source-map location in stderr, got:\n{stderr}"
    );
    let manifest_after_fail = fs::read_to_string(&manifest_path).expect("old manifest kept");
    assert_eq!(manifest1, manifest_after_fail, "manifest updated on failed build");

    // Fix the source: hash changes, build succeeds and manifest updates.
    fs::write(&src, "module main;\nfunc main() -> i32 {\n  return 1;\n}\n").unwrap();
    let good = Command::new(pawift_bin())
        .args(["build", src.to_str().unwrap(), "--release"])
        .output()
        .expect("build 3");
    assert!(
        good.status.success(),
        "fixed build failed:\n{}",
        String::from_utf8_lossy(&good.stderr)
    );
    let manifest2 = fs::read_to_string(&manifest_path).unwrap();
    assert_ne!(manifest1, manifest2);
    let _ = fs::remove_dir_all(&dir);
}

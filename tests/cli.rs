use std::fs;
use std::process::Command;

fn pawift_bin() -> &'static str {
    env!("CARGO_BIN_EXE_pawift")
}

#[test]
fn cli_version_and_help() {
    let ver = Command::new(pawift_bin())
        .arg("version")
        .output()
        .expect("failed to run pawift version");
    assert!(ver.status.success());
    let stdout = String::from_utf8_lossy(&ver.stdout);
    assert!(stdout.contains("pawift 0.1.0"), "unexpected version: {stdout}");

    let help = Command::new(pawift_bin())
        .arg("help")
        .output()
        .expect("failed to run pawift help");
    assert!(help.status.success());
    let h_out = String::from_utf8_lossy(&help.stdout);
    assert!(h_out.contains("pawift <COMMAND>"));
}

#[test]
fn cli_init_check_build_run_fmt_clean_workflow() {
    let tmp = std::env::temp_dir().join("pawift_cli_workflow_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    // 1. pawift init demo_app
    let init = Command::new(pawift_bin())
        .args(["init", "demo_app"])
        .current_dir(&tmp)
        .output()
        .expect("failed to run pawift init");
    assert!(
        init.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&init.stderr)
    );

    let proj = tmp.join("demo_app");
    assert!(proj.join("pawift.toml").exists());
    assert!(proj.join("src/main.sw").exists());

    // 2. pawift check (reads pawift.toml)
    let check = Command::new(pawift_bin())
        .arg("check")
        .current_dir(&proj)
        .output()
        .expect("failed to run pawift check");
    assert!(
        check.status.success(),
        "check failed: {}",
        String::from_utf8_lossy(&check.stderr)
    );

    // 3. pawift fmt --check
    let fmt = Command::new(pawift_bin())
        .args(["fmt", "--check"])
        .current_dir(&proj)
        .output()
        .expect("failed to run pawift fmt");
    assert!(fmt.status.success());

    // 4. pawift run (builds with RealtimeGuard and executes -> exit 0)
    let run = Command::new(pawift_bin())
        .arg("run")
        .current_dir(&proj)
        .output()
        .expect("failed to run pawift run");
    assert!(
        run.status.success(),
        "run failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(proj.join(".pawift").exists());

    // 5. pawift build --release
    let build = Command::new(pawift_bin())
        .args(["build", "--release"])
        .current_dir(&proj)
        .output()
        .expect("failed to run pawift build --release");
    assert!(
        build.status.success(),
        "build --release failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );

    // 6. pawift clean
    let clean = Command::new(pawift_bin())
        .arg("clean")
        .current_dir(&proj)
        .output()
        .expect("failed to run pawift clean");
    assert!(clean.status.success());
    assert!(!proj.join(".pawift").exists());

    // 7. Single-file build: binary next to source, artifacts inside .pawift/
    let sf_dir = tmp.join("single");
    fs::create_dir_all(&sf_dir).unwrap();
    let sf = sf_dir.join("hello.sw");
    fs::write(&sf, "func main() -> i32 { return 0; }\n").unwrap();
    let sf_build = Command::new(pawift_bin())
        .args(["build", sf.to_str().unwrap()])
        .output()
        .expect("failed to build single file");
    assert!(
        sf_build.status.success(),
        "single-file build failed: {}",
        String::from_utf8_lossy(&sf_build.stderr)
    );
    assert!(sf_dir.join("hello").exists(), "binary should be next to source");
    assert!(sf_dir.join(".pawift/hello.pas").exists(), "artifacts should be in .pawift/");
    assert!(!sf_dir.join("hello.pas").exists(), "source dir should stay clean");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn cli_install_and_path_resolution_priority() {
    let tmp = std::env::temp_dir().join("pawift_cli_install_test");
    let _ = fs::remove_dir_all(&tmp);
    let prefix = tmp.join("prefix");
    let app_dir = tmp.join("app");
    fs::create_dir_all(&app_dir).unwrap();

    // 1. pawift install --prefix <prefix> --no-symlink
    let inst = Command::new(pawift_bin())
        .args(["install", "--prefix", prefix.to_str().unwrap(), "--no-symlink"])
        .output()
        .expect("failed to run pawift install");
    assert!(
        inst.status.success(),
        "install failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&inst.stdout),
        String::from_utf8_lossy(&inst.stderr)
    );

    let installed_bin = prefix.join("bin/pawift");
    assert!(installed_bin.exists(), "installed binary missing");
    assert!(prefix.join("runtime/s2p_rt.pas").exists(), "installed runtime missing");
    assert!(prefix.join("lib").is_dir(), "installed lib/ dir missing");

    // 2. Place a library module into <prefix>/lib/dspmath.sw and import it without -I
    fs::write(
        prefix.join("lib/dspmath.sw"),
        "module dspmath;\n\n@pub\n@realtime\nfunc magic() -> i32 {\n  return 42;\n}\n",
    )
    .unwrap();

    let app_sw = app_dir.join("use_lib.sw");
    fs::write(
        &app_sw,
        "module use_lib;\nimport dspmath;\nimport math;\n\nfunc main() -> i32 {\n  if dspmath.magic() == 42 && math.abs_i32(-5) == 5 {\n    return 0;\n  }\n  return 1;\n}\n",
    )
    .unwrap();

    // Run installed binary with PAWIFT_HOME cleared -> must resolve <exe>/../{runtime,lib}
    let run1 = Command::new(&installed_bin)
        .args(["run", app_sw.to_str().unwrap()])
        .env_remove("PAWIFT_HOME")
        .current_dir(&app_dir)
        .output()
        .expect("failed to execute installed pawift");
    assert!(
        run1.status.success(),
        "installed pawift run failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&run1.stdout),
        String::from_utf8_lossy(&run1.stderr)
    );

    // 3. PAWIFT_HOME takes priority over <exe>/../lib
    let override_home = tmp.join("override_home");
    fs::create_dir_all(override_home.join("lib")).unwrap();
    fs::create_dir_all(override_home.join("runtime")).unwrap();
    fs::copy(
        prefix.join("runtime/s2p_rt.pas"),
        override_home.join("runtime/s2p_rt.pas"),
    )
    .unwrap();
    fs::write(
        override_home.join("lib/dspmath.sw"),
        "module dspmath;\n\n@pub\n@realtime\nfunc magic() -> i32 {\n  return 99;\n}\n",
    )
    .unwrap();

    let app2_sw = app_dir.join("use_override.sw");
    fs::write(
        &app2_sw,
        "module use_override;\nimport dspmath;\n\nfunc main() -> i32 {\n  if dspmath.magic() == 99 {\n    return 0;\n  }\n  return 1;\n}\n",
    )
    .unwrap();

    let run2 = Command::new(&installed_bin)
        .args(["run", app2_sw.to_str().unwrap()])
        .env("PAWIFT_HOME", &override_home)
        .current_dir(&app_dir)
        .output()
        .expect("failed to execute installed pawift with PAWIFT_HOME");
    assert!(
        run2.status.success(),
        "PAWIFT_HOME override run failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&run2.stdout),
        String::from_utf8_lossy(&run2.stderr)
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn cli_run_bare_relative_filename() {
    let tmp = std::env::temp_dir().join("pawift_cli_bare_relative_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fs::write(
        tmp.join("main.sw"),
        "func main() -> i32 { return 0; }\n",
    )
    .unwrap();

    // Regression: `pawift run main.sw` (no directory component) used to
    // panic because the output binary path was a bare filename.
    let run = Command::new(pawift_bin())
        .args(["run", "main.sw"])
        .current_dir(&tmp)
        .output()
        .expect("failed to run pawift run");
    assert!(
        run.status.success(),
        "run failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(tmp.join("main").exists(), "expected built binary next to main.sw");
}

#[test]
fn cli_release_guard_enables_runtime_guard() {
    let dir = std::env::temp_dir().join(format!("pawift_cli_guard_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("main.sw");
    fs::write(&src, "func main() -> i32 { return 0; }\n").unwrap();
    let out = Command::new(pawift_bin())
        .args(["build", "--release", "--guard", "-v", src.to_str().unwrap()])
        .output()
        .expect("failed to run pawift build --release --guard -v");
    assert!(
        out.status.success(),
        "release guard build failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        log.contains("-dS2P_RT_GUARD"),
        "expected guard define in fpc invocation, got: {log}"
    );
    let _ = fs::remove_dir_all(&dir);
}

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command};

mod lsp;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone)]
struct ProjectConfig {
    name: String,
    #[allow(dead_code)]
    version: String,
    entry: PathBuf,
    #[allow(dead_code)]
    kind: String, // "bin" | "lib"
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        print_help();
        process::exit(0);
    }

    match args[0].as_str() {
        "init" => cmd_init(&args[1..]),
        "build" => cmd_build(&args[1..]),
        "run" => cmd_run(&args[1..]),
        "check" => cmd_check(&args[1..]),
        "test" => cmd_test(&args[1..]),
        "lsp" => cmd_lsp(&args[1..]),
        "fmt" => cmd_fmt(&args[1..]),
        "clean" => cmd_clean(&args[1..]),
        "install" => cmd_install(&args[1..]),
        "version" | "--version" | "-V" => {
            println!("pawift {VERSION} (Free Pascal backend)");
        }
        "help" | "--help" | "-h" => {
            print_help();
        }
        other => {
            eprintln!("error: unknown command '{other}'\n");
            print_help();
            process::exit(2);
        }
    }
}

fn print_help() {
    println!(
        "pawift {VERSION} — Swift-style to Free Pascal Transpiler

USAGE:
    pawift <COMMAND> [OPTIONS]

COMMANDS:
    init [name] [--lib]                     Create a new Pawift project (pawift.toml + src/)
    build [file.sw] [OPTIONS]               Compile .sw source or project to native binary
        --debug                             Debug build with RealtimeGuard (default)
        --release                           Release build (-O3 -CfSSE42)
        --guard                             Enable debug runtime guards in release builds
        --emit-pas                          Emit .pas files only (skip fpc)
        --emit-header <file.h>              Emit a C99 header for @export/@repr(C)
        -I <dir>                            Add unit import search directory
        -o <path>                           Output directory or binary path
        -v, --verbose                       Show fpc invocation details
    run [file.sw] [-- args...]              Build and execute binary
    check [file.sw] [-I <dir>]              Typecheck and verify @realtime effects only
    test [file.sw]                          Build and run test file(s) with RealtimeGuard
    lsp [-I <dir>]                          Run Language Server Protocol server on stdio
    fmt [--check] [path]                    Format .sw source file(s)
    clean [--all]                           Remove build artifacts (.pawift/)
    install [--prefix <dir>] [--no-symlink] Install pawift, runtime/, and lib/ (default: ~/.pawift)
    version                                 Print compiler version
    help                                    Show this help message"
    );
}

fn load_project_config(dir: &Path) -> Option<ProjectConfig> {
    let toml_path = dir.join("pawift.toml");
    let content = fs::read_to_string(&toml_path).ok()?;
    let mut name = dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("app")
        .to_string();
    let mut version = "0.1.0".to_string();
    let mut entry = PathBuf::from("src/main.sw");
    let mut kind = "bin".to_string();

    for raw_line in content.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'');
            match key {
                "name" => name = val.to_string(),
                "version" => version = val.to_string(),
                "entry" => entry = PathBuf::from(val),
                "type" => kind = val.to_string(),
                _ => {}
            }
        }
    }

    Some(ProjectConfig {
        name,
        version,
        entry: dir.join(entry),
        kind,
    })
}

/// Normalize a bare filename (`main.sw`, whose `parent()` is `Some("")`)
/// to `./main.sw` so downstream `parent().join(...)` produces a path with
/// a directory component (FPC `-o` output placement and `Command::new`
/// both misbehave on bare filenames).
fn with_parent_dir(p: PathBuf) -> PathBuf {
    match p.parent() {
        Some(par) if !par.as_os_str().is_empty() => p,
        _ => PathBuf::from(".").join(p),
    }
}

fn resolve_entry(explicit: Option<PathBuf>) -> (PathBuf, Option<ProjectConfig>) {
    if let Some(p) = explicit {
        return (with_parent_dir(p), None);
    }
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if let Some(cfg) = load_project_config(&cwd) {
        let entry = with_parent_dir(cfg.entry.clone());
        return (entry, Some(cfg));
    }
    eprintln!("error: no input file specified and no pawift.toml found in current directory");
    process::exit(2);
}

fn cmd_init(args: &[String]) {
    let mut name: Option<String> = None;
    let mut is_lib = false;
    for a in args {
        match a.as_str() {
            "--lib" => is_lib = true,
            s if s.starts_with('-') => {
                eprintln!("error: unknown option '{s}' for init");
                process::exit(2);
            }
            s => name = Some(s.to_string()),
        }
    }

    let (target_dir, pkg_name) = match name {
        Some(n) => (PathBuf::from(&n), n),
        None => {
            let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            let n = cwd
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("my_app")
                .to_string();
            (cwd, n)
        }
    };

    let src_dir = target_dir.join("src");
    if let Err(e) = fs::create_dir_all(&src_dir) {
        eprintln!("error: failed to create {}: {e}", src_dir.display());
        process::exit(1);
    }

    let entry_rel = if is_lib { "src/lib.sw" } else { "src/main.sw" };
    let pkg_type = if is_lib { "lib" } else { "bin" };
    let toml_content = format!(
        "[package]\nname = \"{pkg_name}\"\nversion = \"0.1.0\"\nentry = \"{entry_rel}\"\ntype = \"{pkg_type}\"\n"
    );
    let toml_path = target_dir.join("pawift.toml");
    if let Err(e) = fs::write(&toml_path, toml_content) {
        eprintln!("error: failed to write {}: {e}", toml_path.display());
        process::exit(1);
    }

    let entry_path = target_dir.join(entry_rel);
    if !entry_path.exists() {
        let template = if is_lib {
            "module lib;\n\n@pub\n@realtime\nfunc gain(x: f32, g: f32) -> f32 {\n  return x * g;\n}\n"
        } else {
            "module main;\n\n@realtime\nfunc gain(x: f32, g: f32) -> f32 {\n  return x * g;\n}\n\nfunc main() -> i32 {\n  if gain(2.0f32, 0.5f32) == 1.0f32 {\n    return 0;\n  }\n  return 1;\n}\n"
        };
        if let Err(e) = fs::write(&entry_path, template) {
            eprintln!("error: failed to write {}: {e}", entry_path.display());
            process::exit(1);
        }
    }

    println!(
        "Initialized Pawift {pkg_type} project '{pkg_name}' at {}",
        target_dir.display()
    );
}

struct BuildOpts {
    input: Option<PathBuf>,
    include_dirs: Vec<PathBuf>,
    output: Option<PathBuf>,
    release: bool,
    guard: bool,
    emit_pas_only: bool,
    emit_header: Option<PathBuf>,
    verbose: bool,
}

fn parse_build_opts(args: &[String]) -> BuildOpts {
    let mut opts = BuildOpts {
        input: None,
        include_dirs: Vec::new(),
        output: None,
        release: false,
        guard: false,
        emit_pas_only: false,
        emit_header: None,
        verbose: false,
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--debug" => opts.release = false,
            "--release" => opts.release = true,
            "--guard" => opts.guard = true,
            "--emit-pas" => opts.emit_pas_only = true,
            "--emit-header" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("error: missing argument for --emit-header");
                    process::exit(2);
                }
                opts.emit_header = Some(PathBuf::from(&args[i]));
            }
            "-v" | "--verbose" => opts.verbose = true,
            "-I" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("error: missing argument for -I");
                    process::exit(2);
                }
                opts.include_dirs.push(PathBuf::from(&args[i]));
            }
            "-o" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("error: missing argument for -o");
                    process::exit(2);
                }
                opts.output = Some(PathBuf::from(&args[i]));
            }
            s if s.starts_with('-') => {
                eprintln!("error: unknown option '{s}'");
                process::exit(2);
            }
            s => opts.input = Some(PathBuf::from(s)),
        }
        i += 1;
    }
    opts
}

fn fnv1a64_hex(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn detect_fpc_version() -> String {
    Command::new("fpc")
        .arg("-iV")
        .output()
        .ok()
        .and_then(|o| {
            if o.status.success() {
                Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
            } else {
                None
            }
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

fn manifest_globals(
    opts: &BuildOpts,
    include_dirs: &[PathBuf],
    runtime_hash: &str,
    fpc_version: &str,
) -> String {
    let mut s = String::new();
    s.push_str("schema=2\n");
    let _ = writeln!(s, "pawift={VERSION}");
    let _ = writeln!(s, "fpc={fpc_version}");
    let _ = writeln!(s, "release={}", if opts.release { 1 } else { 0 });
    let _ = writeln!(s, "guard={}", if opts.guard { 1 } else { 0 });
    let _ = writeln!(s, "runtime_hash={runtime_hash}");
    for dir in include_dirs {
        let abs = fs::canonicalize(dir).unwrap_or_else(|_| dir.clone());
        let _ = writeln!(s, "include={}", abs.display());
    }
    s
}

fn manifest_units_section(
    units: &[(String, String)],
    unit_deps: &std::collections::HashMap<String, Vec<String>>,
) -> String {
    let mut s = String::new();
    for (name, pas) in units {
        let hash = fnv1a64_hex(pas.as_bytes());
        let deps = unit_deps
            .get(name)
            .map(|v| v.join(","))
            .unwrap_or_default();
        let _ = writeln!(s, "unit={name}|{hash}|{deps}");
    }
    s
}

fn parse_manifest_units(section: &str) -> std::collections::HashMap<String, (String, Vec<String>)> {
    let mut out = std::collections::HashMap::new();
    for line in section.lines() {
        if let Some(rest) = line.strip_prefix("unit=") {
            let mut parts = rest.splitn(3, '|');
            if let (Some(name), Some(hash), Some(deps)) = (parts.next(), parts.next(), parts.next()) {
                let deps = deps
                    .split(',')
                    .filter(|d| !d.is_empty())
                    .map(|d| d.to_string())
                    .collect();
                out.insert(name.to_string(), (hash.to_string(), deps));
            }
        }
    }
    out
}

fn write_c_header(
    path: &Path,
    entry_name: &str,
    units: &[(String, String)],
    headers: &std::collections::HashMap<String, String>,
) {
    let guard: String = entry_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' })
        .collect();
    let mut out = String::new();
    let _ = writeln!(out, "/* Generated by Pawift {VERSION}. Do not edit. */");
    let _ = writeln!(out, "#ifndef PAWIFT_{guard}_H");
    let _ = writeln!(out, "#define PAWIFT_{guard}_H");
    out.push_str("#include <stdint.h>\n#include <stdbool.h>\n#include <stddef.h>\n");
    out.push_str("#ifdef __cplusplus\nextern \"C\" {\n#endif\n\n");
    for (uname, _) in units {
        if let Some(body) = headers.get(uname) {
            if !body.trim().is_empty() {
                out.push_str(body);
                if !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push('\n');
            }
        }
    }
    out.push_str("#ifdef __cplusplus\n}\n#endif\n#endif\n");
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    if let Err(e) = fs::write(path, out) {
        eprintln!("error: failed to write header {}: {e}", path.display());
        process::exit(1);
    }
}

fn build_internal(opts: &BuildOpts) -> Option<PathBuf> {
    let (entry_path, project_cfg) = resolve_entry(opts.input.clone());
    if !entry_path.exists() {
        eprintln!("error: input file not found: {}", entry_path.display());
        process::exit(1);
    }

    let include_dirs = effective_include_dirs(&opts.include_dirs);
    let res = pawift::multiunit::compile_project(&entry_path, &include_dirs, true);
    for (unit, d) in &res.diags {
        print_sw_diag(unit, d, &entry_path, &include_dirs);
    }
    if res.has_errors() {
        process::exit(1);
    }

    if let Some(header_path) = &opts.emit_header {
        write_c_header(header_path, &res.units.last().map(|(n, _)| n.as_str()).unwrap_or("app"), &res.units, &res.c_headers);
        if opts.verbose {
            println!("Emitted C header {}", header_path.display());
        }
    }

    let is_single_file = project_cfg.is_none();
    let work_dir = if opts.emit_pas_only {
        opts.output.clone().unwrap_or_else(|| {
            entry_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf()
        })
    } else if is_single_file {
        entry_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(".pawift")
    } else {
        PathBuf::from(".pawift")
    };
    if let Err(e) = fs::create_dir_all(&work_dir) {
        eprintln!("error: failed to create {}: {e}", work_dir.display());
        process::exit(1);
    }

    let runtime_hash = fs::read(resolve_runtime_dir().join("s2p_rt.pas"))
        .map(|b| fnv1a64_hex(&b))
        .unwrap_or_else(|_| "missing".to_string());
    let fpc_version = if opts.emit_pas_only {
        "n/a".to_string()
    } else {
        detect_fpc_version()
    };
    let new_globals = manifest_globals(opts, &include_dirs, &runtime_hash, &fpc_version);
    let new_units_section = manifest_units_section(&res.units, &res.unit_deps);
    let manifest_path = work_dir.join("build-manifest");
    let old_manifest = fs::read_to_string(&manifest_path).ok();
    let (globals_changed, invalidated) = if let Some(old) = old_manifest.as_deref() {
        if let Some((old_globals, old_units_section)) = old.split_once("--units--\n") {
            let old_units = parse_manifest_units(old_units_section);
            if old_globals != new_globals {
                (true, res.units.iter().map(|(n, _)| n.clone()).collect())
            } else {
                let mut inv: std::collections::HashSet<String> = res
                    .units
                    .iter()
                    .filter_map(|(name, pas)| {
                        let hash = fnv1a64_hex(pas.as_bytes());
                        match old_units.get(name) {
                            Some((old_hash, _)) if *old_hash == hash => None,
                            _ => Some(name.clone()),
                        }
                    })
                    .collect();
                let project_units: std::collections::HashSet<&str> =
                    res.units.iter().map(|(n, _)| n.as_str()).collect();
                loop {
                    let mut grew = false;
                    for (name, _) in &res.units {
                        if inv.contains(name) {
                            continue;
                        }
                        let dep_changed = res
                            .unit_deps
                            .get(name)
                            .map(|deps| {
                                deps.iter().any(|d| {
                                    project_units.contains(d.as_str()) && inv.contains(d)
                                })
                            })
                            .unwrap_or(false);
                        if dep_changed {
                            inv.insert(name.clone());
                            grew = true;
                        }
                    }
                    if !grew {
                        break;
                    }
                }
                (false, inv)
            }
        } else {
            (true, res.units.iter().map(|(n, _)| n.clone()).collect())
        }
    } else {
        (true, res.units.iter().map(|(n, _)| n.clone()).collect())
    };
    let _ = globals_changed;

    let mut root_pas = None;
    for (uname, pas) in &res.units {
        let p = work_dir.join(format!("{uname}.pas"));
        let changed = fs::read_to_string(&p).ok().as_deref() != Some(pas.as_str());
        if changed || invalidated.contains(uname) {
            let _ = fs::remove_file(work_dir.join(format!("{uname}.ppu")));
            let _ = fs::remove_file(work_dir.join(format!("{uname}.o")));
        }
        if changed {
            if let Err(e) = fs::write(&p, pas) {
                eprintln!("error: failed to write {}: {e}", p.display());
                process::exit(1);
            }
        }
        root_pas = Some(p);
    }

    if opts.emit_pas_only {
        if opts.verbose {
            println!("Emitted {} Pascal unit(s) into {}", res.units.len(), work_dir.display());
        }
        return root_pas;
    }

    let root_pas_path = root_pas.expect("expected at least one unit");
    let bin_name = project_cfg
        .as_ref()
        .map(|c| c.name.clone())
        .unwrap_or_else(|| {
            entry_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("app")
                .to_string()
        });
    let final_bin = opts.output.clone().unwrap_or_else(|| {
        if is_single_file {
            entry_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(&bin_name)
        } else {
            work_dir.join(&bin_name)
        }
    });

    let rt_dir = resolve_runtime_dir();
    let mut cmd = Command::new("fpc");
    // -CfSSE42 is an x86_64 FPC flag (accepted on Linux and macOS Intel
    // targets); omit it on non-x86_64 hosts (e.g. Apple Silicon).
    let cpu_args: &[&str] = if cfg!(target_arch = "x86_64") {
        &["-CfSSE42"]
    } else {
        &[]
    };
    if opts.release {
        cmd.arg("-O3").args(cpu_args).args(["-Cr-", "-Sew"]);
        if opts.guard {
            cmd.arg("-dS2P_RT_GUARD");
        }
    } else {
        cmd.arg("-O1")
            .args(cpu_args)
            .args(["-Cr-", "-Sew", "-dS2P_RT_GUARD"]);
    }
    cmd.arg(format!("-Fu{}", rt_dir.display()))
        .arg(format!("-Fu{}", work_dir.display()))
        .arg(format!("-FU{}", work_dir.display()))
        .arg(format!("-o{}", final_bin.display()))
        .arg(&root_pas_path);

    if opts.verbose {
        println!("Running: {:?}", cmd);
    }

    let fpc_out = cmd.output().expect("failed to invoke fpc");
    if !fpc_out.status.success() {
        let stdout = String::from_utf8_lossy(&fpc_out.stdout);
        let stderr = String::from_utf8_lossy(&fpc_out.stderr);
        print_fpc_diagnostics(
            &stdout,
            &stderr,
            &work_dir,
            &entry_path,
            &include_dirs,
            &res.source_maps,
        );
        process::exit(fpc_out.status.code().unwrap_or(1));
    }

    let _ = fs::write(
        &manifest_path,
        format!("{new_globals}--units--\n{new_units_section}"),
    );
    Some(final_bin)
}

fn cmd_build(args: &[String]) {
    let opts = parse_build_opts(args);
    let _ = build_internal(&opts);
}

fn cmd_run(args: &[String]) {
    let split = args.iter().position(|a| a == "--");
    let (build_args, prog_args) = match split {
        Some(idx) => (&args[..idx], &args[idx + 1..]),
        None => (args, &[][..]),
    };
    let opts = parse_build_opts(build_args);
    if opts.emit_pas_only {
        eprintln!("error: --emit-pas cannot be combined with run");
        process::exit(2);
    }
    let bin = build_internal(&opts).expect("expected built binary");
    let status = Command::new(&bin)
        .args(prog_args)
        .status()
        .expect("failed to execute binary");
    process::exit(status.code().unwrap_or(1));
}

fn cmd_check(args: &[String]) {
    let mut input: Option<PathBuf> = None;
    let mut include_dirs: Vec<PathBuf> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-I" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("error: missing argument for -I");
                    process::exit(2);
                }
                include_dirs.push(PathBuf::from(&args[i]));
            }
            s if s.starts_with('-') => {
                eprintln!("error: unknown option '{s}' for check");
                process::exit(2);
            }
            s => input = Some(PathBuf::from(s)),
        }
        i += 1;
    }
    let (entry_path, _) = resolve_entry(input);
    let include_dirs = effective_include_dirs(&include_dirs);
    let res = pawift::multiunit::compile_project(&entry_path, &include_dirs, false);
    for (unit, d) in &res.diags {
        print_sw_diag(unit, d, &entry_path, &include_dirs);
    }
    if res.has_errors() {
        process::exit(1);
    }
}

fn cmd_test(args: &[String]) {
    let mut files: Vec<PathBuf> = Vec::new();
    for a in args {
        if a.starts_with('-') {
            eprintln!("error: unknown option '{a}' for test");
            process::exit(2);
        }
        files.push(PathBuf::from(a));
    }
    if files.is_empty() {
        let tests_dir = PathBuf::from("tests");
        if tests_dir.is_dir() {
            if let Ok(entries) = fs::read_dir(&tests_dir) {
                for ent in entries.flatten() {
                    let p = ent.path();
                    if p.extension().and_then(|s| s.to_str()) == Some("sw") {
                        files.push(p);
                    }
                }
            }
        }
        files.sort();
    }
    if files.is_empty() {
        eprintln!("no .sw test files found");
        process::exit(1);
    }

    let mut passed = 0usize;
    let mut failed = 0usize;
    for f in files {
        let opts = BuildOpts {
            input: Some(f.clone()),
            include_dirs: Vec::new(),
            output: None,
            release: false,
            guard: false,
            emit_pas_only: false,
            emit_header: None,
            verbose: false,
        };
        let bin = build_internal(&opts).unwrap();
        let status = Command::new(&bin).status().expect("failed to execute test");
        let _ = fs::remove_file(&bin);
        if status.success() {
            println!("ok   {}", f.display());
            passed += 1;
        } else {
            println!(
                "FAIL {} (exit={})",
                f.display(),
                status.code().unwrap_or(-1)
            );
            failed += 1;
        }
    }
    println!("\ntest result: {passed} passed, {failed} failed");
    if failed > 0 {
        process::exit(1);
    }
}

fn cmd_lsp(args: &[String]) -> ! {
    let mut include_dirs: Vec<PathBuf> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-I" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("error: missing argument for -I");
                    process::exit(2);
                }
                include_dirs.push(PathBuf::from(&args[i]));
            }
            other => {
                eprintln!("error: unknown option '{other}' for lsp");
                process::exit(2);
            }
        }
        i += 1;
    }
    let include_dirs = effective_include_dirs(&include_dirs);
    process::exit(lsp::run(include_dirs));
}

fn cmd_fmt(args: &[String]) {
    let mut check_only = false;
    let mut targets: Vec<PathBuf> = Vec::new();
    for a in args {
        match a.as_str() {
            "--check" => check_only = true,
            s if s.starts_with('-') => {
                eprintln!("error: unknown option '{s}' for fmt");
                process::exit(2);
            }
            s => targets.push(PathBuf::from(s)),
        }
    }
    if targets.is_empty() {
        targets.push(PathBuf::from("src"));
    }

    let mut files = Vec::new();
    for t in targets {
        collect_sw_files(&t, &mut files);
    }
    files.sort();

    let mut needs_fmt = false;
    for f in files {
        let Ok(orig) = fs::read_to_string(&f) else {
            continue;
        };
        let formatted = pawift::fmt::format_source(&orig);
        if formatted != orig {
            if check_only {
                eprintln!("needs formatting: {}", f.display());
                needs_fmt = true;
            } else if let Err(e) = fs::write(&f, formatted) {
                eprintln!("error: failed to format {}: {e}", f.display());
                process::exit(1);
            }
        }
    }
    if check_only && needs_fmt {
        process::exit(1);
    }
}

fn collect_sw_files(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_file() {
        if path.extension().and_then(|s| s.to_str()) == Some("sw") {
            out.push(path.to_path_buf());
        }
    } else if path.is_dir() {
        if let Ok(entries) = fs::read_dir(path) {
            for ent in entries.flatten() {
                collect_sw_files(&ent.path(), out);
            }
        }
    }
}

fn cmd_clean(args: &[String]) {
    let all = args.iter().any(|a| a == "--all");
    let cwd = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let build_dir = cwd.join(".pawift");
    if build_dir.exists() {
        let _ = fs::remove_dir_all(&build_dir);
    }
    if all {
        if let Ok(entries) = fs::read_dir(&cwd) {
            for ent in entries.flatten() {
                let p = ent.path();
                if matches!(
                    p.extension().and_then(|s| s.to_str()),
                    Some("o" | "ppu" | "pas")
                ) {
                    let _ = fs::remove_file(p);
                }
            }
        }
    }
}

/// Resolve runtime directory priority:
/// 1. $PAWIFT_HOME/runtime
/// 2. <canonicalized current_exe>/../runtime
/// 3. CARGO_MANIFEST_DIR/runtime (dev fallback)
fn resolve_runtime_dir() -> PathBuf {
    if let Some(home) = env::var_os("PAWIFT_HOME").filter(|v| !v.is_empty()) {
        let p = PathBuf::from(home).join("runtime");
        if p.is_dir() {
            return p;
        }
    }
    if let Ok(exe) = env::current_exe() {
        let real = fs::canonicalize(&exe).unwrap_or(exe);
        if let Some(prefix) = real.parent().and_then(|p| p.parent()) {
            let p = prefix.join("runtime");
            if p.is_dir() {
                return p;
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("runtime")
}

/// Resolve standard library directory priority:
/// 1. $PAWIFT_HOME/lib
/// 2. <canonicalized current_exe>/../lib
/// 3. CARGO_MANIFEST_DIR/lib (dev fallback)
fn resolve_lib_dir() -> Option<PathBuf> {
    if let Some(home) = env::var_os("PAWIFT_HOME").filter(|v| !v.is_empty()) {
        let p = PathBuf::from(home).join("lib");
        if p.is_dir() {
            return Some(p);
        }
    }
    if let Ok(exe) = env::current_exe() {
        let real = fs::canonicalize(&exe).unwrap_or(exe);
        if let Some(prefix) = real.parent().and_then(|p| p.parent()) {
            let p = prefix.join("lib");
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("lib");
    if dev.is_dir() {
        return Some(dev);
    }
    None
}

fn effective_include_dirs(user_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut dirs = user_dirs.to_vec();
    if let Some(lib_dir) = resolve_lib_dir() {
        // Standard library layout: lib/core (tracked), lib/vendor (third-party
        // wrappers). Keep the lib root as a legacy/custom-module fallback.
        for sub in ["core", "vendor"] {
            let p = lib_dir.join(sub);
            if p.is_dir() && !dirs.contains(&p) {
                dirs.push(p);
            }
        }
        if !dirs.contains(&lib_dir) {
            dirs.push(lib_dir);
        }
    }
    dirs
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    let canon_src = fs::canonicalize(src).ok();
    let canon_dst = fs::canonicalize(dst).ok();
    if canon_src.is_some() && canon_src == canon_dst {
        return Ok(());
    }
    for ent in fs::read_dir(src)? {
        let ent = ent?;
        let s = ent.path();
        let d = dst.join(ent.file_name());
        if s.is_dir() {
            copy_dir_recursive(&s, &d)?;
        } else if s.is_file() {
            fs::copy(&s, &d)?;
        }
    }
    Ok(())
}

fn cmd_install(args: &[String]) {
    let mut prefix: Option<PathBuf> = None;
    let mut no_symlink = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--prefix" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("error: missing argument for --prefix");
                    process::exit(2);
                }
                prefix = Some(PathBuf::from(&args[i]));
            }
            "--no-symlink" => no_symlink = true,
            s => {
                eprintln!("error: unknown option '{s}' for install");
                process::exit(2);
            }
        }
        i += 1;
    }

    let home = env::var_os("HOME").map(PathBuf::from);
    let prefix = match prefix {
        Some(p) => p,
        None => match &home {
            Some(h) => h.join(".pawift"),
            None => {
                eprintln!("error: HOME is not set; specify --prefix <dir>");
                process::exit(1);
            }
        },
    };

    let bin_dir = prefix.join("bin");
    let rt_dst = prefix.join("runtime");
    let lib_dst = prefix.join("lib");

    for d in [&bin_dir, &rt_dst, &lib_dst] {
        if let Err(e) = fs::create_dir_all(d) {
            eprintln!("error: failed to create {}: {e}", d.display());
            process::exit(1);
        }
    }

    // 1. Install binary
    let cur_exe = env::current_exe().unwrap_or_else(|e| {
        eprintln!("error: cannot locate current executable: {e}");
        process::exit(1);
    });
    let src_exe = fs::canonicalize(&cur_exe).unwrap_or(cur_exe);
    let dst_exe = bin_dir.join("pawift");
    let same_exe = fs::canonicalize(&dst_exe).ok().as_ref() == Some(&src_exe);
    if !same_exe {
        let tmp_exe = bin_dir.join(".pawift.tmp");
        if let Err(e) = fs::copy(&src_exe, &tmp_exe) {
            eprintln!("error: failed to copy binary to {}: {e}", tmp_exe.display());
            process::exit(1);
        }
        if let Err(e) = fs::rename(&tmp_exe, &dst_exe) {
            let _ = fs::remove_file(&tmp_exe);
            eprintln!("error: failed to install binary to {}: {e}", dst_exe.display());
            process::exit(1);
        }
    }

    // 2. Install runtime/
    let rt_src = resolve_runtime_dir();
    if rt_src.is_dir() {
        if let Err(e) = copy_dir_recursive(&rt_src, &rt_dst) {
            eprintln!("error: failed to copy runtime from {}: {e}", rt_src.display());
            process::exit(1);
        }
    } else {
        eprintln!("warning: runtime directory not found at {}", rt_src.display());
    }

    // 3. Install lib/ (if present)
    if let Some(lib_src) = resolve_lib_dir() {
        if let Err(e) = copy_dir_recursive(&lib_src, &lib_dst) {
            eprintln!("error: failed to copy lib from {}: {e}", lib_src.display());
            process::exit(1);
        }
    }

    println!("Installed pawift to {}", prefix.display());
    println!("  binary : {}", dst_exe.display());
    println!("  runtime: {}", rt_dst.display());
    println!("  lib    : {}", lib_dst.display());

    // 4. Symlink ~/.local/bin/pawift -> <prefix>/bin/pawift
    if !no_symlink {
        #[cfg(unix)]
        if let Some(h) = home {
            let local_bin = h.join(".local/bin");
            if let Err(e) = fs::create_dir_all(&local_bin) {
                eprintln!("warning: failed to create {}: {e}", local_bin.display());
                return;
            }
            let link_path = local_bin.join("pawift");
            if fs::symlink_metadata(&link_path).is_ok() {
                let _ = fs::remove_file(&link_path);
            }
            let target = fs::canonicalize(&dst_exe).unwrap_or(dst_exe);
            if let Err(e) = std::os::unix::fs::symlink(&target, &link_path) {
                eprintln!("warning: failed to create symlink {}: {e}", link_path.display());
            } else {
                println!("  symlink: {} -> {}", link_path.display(), target.display());
            }
        }
    }
}

fn find_unit_sw_file(unit: &str, entry_path: &Path, include_dirs: &[PathBuf]) -> Option<PathBuf> {
    if entry_path.file_stem().and_then(|s| s.to_str()) == Some(unit) {
        return Some(entry_path.to_path_buf());
    }
    let fname = format!("{unit}.sw");
    if let Some(parent) = entry_path.parent() {
        let cand = parent.join(&fname);
        if cand.is_file() {
            return Some(cand);
        }
    }
    for dir in include_dirs {
        let cand = dir.join(&fname);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn byte_offset_to_line_col(src: &str, offset: usize) -> (usize, usize, &str) {
    let clamped = offset.min(src.len());
    let mut line_no = 1usize;
    let mut line_start = 0usize;
    for (idx, b) in src.as_bytes()[..clamped].iter().enumerate() {
        if *b == b'\n' {
            line_no += 1;
            line_start = idx + 1;
        }
    }
    let line_end = src[line_start..]
        .find('\n')
        .map(|i| line_start + i)
        .unwrap_or(src.len());
    let line_text = src[line_start..line_end].trim_end_matches('\r');
    let col = clamped.saturating_sub(line_start) + 1;
    (line_no, col, line_text)
}

fn print_sw_diag(
    unit: &str,
    d: &pawift::diag::Diag,
    entry_path: &Path,
    include_dirs: &[PathBuf],
) {
    if let Some(sw_path) = find_unit_sw_file(unit, entry_path, include_dirs) {
        if let Ok(src) = fs::read_to_string(&sw_path) {
            let (line, col, text) = byte_offset_to_line_col(&src, d.span.lo as usize);
            eprintln!("[{unit}] {}: {}", d.code, d.message);
            eprintln!("  --> {}:{line}:{col}", sw_path.display());
            eprintln!("   |");
            eprintln!("{line:>3}| {text}");
            let pad = " ".repeat(col.saturating_sub(1));
            eprintln!("   | {pad}^");
            return;
        }
    }
    eprintln!("[{unit}] {}: {}", d.code, d.message);
}

/// Parse FPC `<unit>.pas(line,col) Error: ...` lines and reverse-map to `<unit>.sw`
/// via enclosing function name / source line matching.
fn print_fpc_diagnostics(
    stdout: &str,
    stderr: &str,
    work_dir: &Path,
    entry_path: &Path,
    include_dirs: &[PathBuf],
    source_maps: &std::collections::HashMap<String, pawift::emit::SourceMap>,
) {
    let mut mapped_any = false;
    for raw in stdout.lines().chain(stderr.lines()) {
        if let Some((unit, pas_line, pas_col, msg)) = parse_fpc_diag_line(raw) {
            mapped_any = true;
            let pas_path = work_dir.join(format!("{unit}.pas"));
            let sw_path = find_unit_sw_file(&unit, entry_path, include_dirs);
            // Preferred path: structural source map emitted alongside the .pas.
            let mut hint_sw: Option<(PathBuf, usize, Option<usize>, String)> = None;
            if let Some(sw_p) = sw_path.clone() {
                if let Ok(sw_src) = fs::read_to_string(&sw_p) {
                    if let Some(span) = source_maps
                        .get(&unit)
                        .and_then(|m| m.lookup(pas_line as u32))
                    {
                        let (ln, col, _) = byte_offset_to_line_col(&sw_src, span.lo as usize);
                        if let Some(line_txt) = sw_src.lines().nth(ln - 1) {
                            hint_sw = Some((sw_p.clone(), ln, Some(col), line_txt.to_string()));
                        }
                    }
                }
            }
            // Fallback for compiler-generated boilerplate outside statement markers.
            if hint_sw.is_none() {
                if let (Ok(pas_src), Some(sw_p)) = (fs::read_to_string(&pas_path), sw_path) {
                    if let Ok(sw_src) = fs::read_to_string(&sw_p) {
                        let pas_lines: Vec<&str> = pas_src.lines().collect();
                        let idx = pas_line.saturating_sub(1).min(pas_lines.len().saturating_sub(1));
                        let offending_pas = pas_lines.get(idx).copied().unwrap_or("").trim();
                        // Find enclosing function/procedure name scanning upward in .pas
                        let mut fn_name: Option<String> = None;
                        for j in (0..=idx).rev() {
                            let l = pas_lines[j].trim();
                            if let Some(rest) = l.strip_prefix("function ").or_else(|| l.strip_prefix("procedure ")) {
                                let name: String = rest
                                    .chars()
                                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                                    .collect();
                                if !name.is_empty() {
                                    fn_name = Some(name);
                                    break;
                                }
                            }
                        }
                        // Try exact line match in .sw (great for @pas { ... } blocks!), else enclosing func
                        let mut sw_line_no = None;
                        if !offending_pas.is_empty() {
                            for (i, sl) in sw_src.lines().enumerate() {
                                if sl.contains(offending_pas) {
                                    sw_line_no = Some(i + 1);
                                    break;
                                }
                            }
                        }
                        if sw_line_no.is_none() {
                            if let Some(ref fname) = fn_name {
                                let needle = format!("func {fname}");
                                for (i, sl) in sw_src.lines().enumerate() {
                                    if sl.contains(&needle) {
                                        sw_line_no = Some(i + 1);
                                        break;
                                    }
                                }
                            }
                        }
                        if let Some(ln) = sw_line_no {
                            let line_txt = sw_src.lines().nth(ln - 1).unwrap_or("").to_string();
                            hint_sw = Some((sw_p, ln, None, line_txt));
                        }
                    }
                }
            }
            eprintln!("fpc: {msg} ({unit}.pas:{pas_line}:{pas_col})");
            if let Some((sw_p, ln, col, txt)) = hint_sw {
                match col {
                    Some(c) => eprintln!("  --> {}:{ln}:{c}", sw_p.display()),
                    None => eprintln!("  --> {}:{ln}", sw_p.display()),
                }
                eprintln!("{ln:>3}| {txt}");
            }
        }
    }
    if !mapped_any {
        eprintln!("fpc failed:");
        if !stdout.is_empty() {
            eprintln!("{stdout}");
        }
        if !stderr.is_empty() {
            eprintln!("{stderr}");
        }
    }
}

fn parse_fpc_diag_line(line: &str) -> Option<(String, usize, usize, String)> {
    let pas_idx = line.find(".pas(")?;
    let before = &line[..pas_idx];
    let unit = before.rsplit(['/', '\\']).next().unwrap_or(before).to_string();
    let after = &line[pas_idx + 5..];
    let close = after.find(')')?;
    let coords = &after[..close];
    let (l_str, c_str) = coords.split_once(',')?;
    let l: usize = l_str.trim().parse().ok()?;
    let c: usize = c_str.trim().parse().ok()?;
    let msg = after[close + 1..].trim().to_string();
    if msg.starts_with("Error:") || msg.starts_with("Fatal:") || msg.starts_with("Warning:") {
        Some((unit, l, c, msg))
    } else {
        None
    }
}

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::ast::{Decl, Program};
use crate::diag::{Diag, Severity};
use crate::emit::{self, EmitOptions};
use crate::lexer;
use crate::parser;
use crate::span::{Interner, Span};
use crate::ty::mangle_pascal_ident;
use crate::typecheck::{
    self, CheckedProgram, EffectSet, FnKey, FuncMonoKey, ImportedFunc, ImportedUnit,
    MonoMethodKey, StructMonoKey, UnitContext,
};

pub struct ProjectOutput {
    pub units: Vec<(String, String)>, // (unit_name, emitted_pascal) in topological order
    pub source_maps: HashMap<String, emit::SourceMap>,
    pub unit_deps: HashMap<String, Vec<String>>,
    pub c_headers: HashMap<String, String>,
    pub diags: Vec<(String, Diag)>,   // (unit_name, diag)
}

impl ProjectOutput {
    pub fn has_errors(&self) -> bool {
        self.diags
            .iter()
            .any(|(_, d)| d.severity == Severity::Error)
    }
}

struct ParsedUnit {
    name: String,
    program: Program,
    imports: Vec<String>,
}

#[derive(Default, Clone)]
struct MonoSeeds {
    struct_monos: HashSet<StructMonoKey>,
    mono_methods: HashSet<MonoMethodKey>,
    func_monos: HashSet<FuncMonoKey>,
}

fn build_imported_unit(
    uname: &str,
    pu: &ParsedUnit,
    checked: &CheckedProgram,
) -> ImportedUnit {
    let mut iu = ImportedUnit {
        name: uname.to_string(),
        ..Default::default()
    };
    iu.priv_names = checked.priv_names.clone();
    for inst in &checked.mono_method_instances {
        let key = crate::typecheck::MonoMethodKey {
            base: inst.base,
            method: inst.method,
            type_args: inst.type_args.clone(),
            const_args: inst.const_args.clone(),
            method_args: inst.method_args.clone(),
        };
        if let Some(eff) = checked
            .final_effects
            .get(&FnKey::MonoMethod(key.clone()))
        {
            iu.pub_mono_method_effects.insert(key, *eff);
        }
    }
    for decl in &pu.program.decls {
        match decl {
            Decl::Const { name, .. } if checked.pub_names.contains(name) => {
                if let Some(ty) = checked.global_types.get(name) {
                    iu.pub_globals.insert(*name, ty.clone());
                }
            }
            Decl::Struct(s) if checked.pub_names.contains(&s.name) => {
                if let Some(sdef) = checked.structs.get(&s.name) {
                    iu.pub_structs.insert(s.name, sdef.clone());
                    for m in &s.methods {
                        let key = FnKey::Method(s.name, m.func.name);
                        let eff = checked
                            .final_effects
                            .get(&key)
                            .copied()
                            .unwrap_or(EffectSet::NONE);
                        iu.pub_method_effects.insert((s.name, m.func.name), eff);
                        if checked.rt_funcs.contains(&key) {
                            iu.pub_method_rt.insert((s.name, m.func.name));
                        }
                    }
                }
            }
            Decl::Enum(e) if checked.pub_names.contains(&e.name) => {
                if let Some(edef) = checked.enums.get(&e.name) {
                    iu.pub_enums.insert(e.name, edef.clone());
                }
            }
            Decl::Interface(i) if checked.pub_names.contains(&i.name) => {
                if let Some(idef) = checked.interfaces.get(&i.name) {
                    iu.pub_interfaces.insert(i.name, idef.clone());
                }
            }
            _ => {}
        }
    }
    for (decl_idx, decl) in pu.program.decls.iter().enumerate() {
        if let Decl::Func(f) = decl {
            if checked.pub_names.contains(&f.name) {
                if let Some(&fid) = checked.func_decl_indices.get(&decl_idx) {
                    let sig = &checked.func_sigs[fid];
                    let eff = checked
                        .final_effects
                        .get(&FnKey::Free(fid))
                        .copied()
                        .unwrap_or(EffectSet::NONE);
                    let mut mono_effects = HashMap::new();
                    for inst in &checked.mono_instances {
                        if inst.func_id == fid {
                            if let Some(meff) = checked
                                .final_effects
                                .get(&FnKey::Mono(fid, inst.type_args.clone()))
                            {
                                mono_effects.insert(inst.type_args.clone(), *meff);
                            }
                        }
                    }
                    iu.pub_funcs.insert(
                        f.name,
                        ImportedFunc {
                            name: f.name,
                            mangled_name: sig.mangled_name.clone(),
                            params: sig.params.clone(),
                            ret: sig.ret.clone(),
                            is_realtime: sig.is_realtime,
                            effects: eff,
                            generics: sig.generics.clone(),
                            const_generics: sig.const_generics.clone(),
                            gen_order: sig.gen_order.clone(),
                            mono_effects,
                        },
                    );
                }
            }
        }
    }
    iu
}

pub fn compile_project(
    root_path: &Path,
    include_dirs: &[PathBuf],
    emit_code: bool,
) -> ProjectOutput {
    let root_dir = root_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let root_name = root_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("main")
        .to_string();

    let mut search_dirs = vec![root_dir];
    search_dirs.extend_from_slice(include_dirs);

    let mut loader = |unit: &str| -> Option<String> {
        if unit == root_name {
            return fs::read_to_string(root_path).ok();
        }
        for dir in &search_dirs {
            let p = dir.join(format!("{unit}.sw"));
            if p.exists() {
                return fs::read_to_string(p).ok();
            }
        }
        None
    };

    compile_with_loader(&root_name, &mut loader, emit_code)
}

/// Like `compile_project`, but open/saved editor buffers can override unit
/// sources by unit name (used by the LSP server for unsaved changes).
pub fn compile_project_with_overrides(
    root_path: &Path,
    include_dirs: &[PathBuf],
    overrides: &HashMap<String, String>,
    emit_code: bool,
) -> ProjectOutput {
    let root_dir = root_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let root_name = root_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("main")
        .to_string();

    let mut search_dirs = vec![root_dir];
    search_dirs.extend_from_slice(include_dirs);

    let mut loader = |unit: &str| -> Option<String> {
        if let Some(text) = overrides.get(unit) {
            return Some(text.clone());
        }
        if unit == root_name {
            return fs::read_to_string(root_path).ok();
        }
        for dir in &search_dirs {
            let p = dir.join(format!("{unit}.sw"));
            if p.exists() {
                return fs::read_to_string(&p).ok();
            }
        }
        None
    };
    compile_with_loader(&root_name, &mut loader, emit_code)
}

pub fn compile_units_in_memory(
    root_name: &str,
    sources: &HashMap<String, String>,
    emit_code: bool,
) -> ProjectOutput {
    let mut loader = |unit: &str| -> Option<String> { sources.get(unit).cloned() };
    compile_with_loader(root_name, &mut loader, emit_code)
}

fn compile_with_loader<F>(root_name: &str, loader: &mut F, emit_code: bool) -> ProjectOutput
where
    F: FnMut(&str) -> Option<String>,
{
    let mut interner = Interner::new();
    let mut diags: Vec<(String, Diag)> = Vec::new();
    let mut parsed: BTreeMap<String, ParsedUnit> = BTreeMap::new();
    let mut visiting: Vec<String> = Vec::new();
    let mut visited: HashSet<String> = HashSet::new();
    let mut topo_order: Vec<String> = Vec::new();

    fn dfs<F>(
        unit_name: &str,
        loader: &mut F,
        interner: &mut Interner,
        parsed: &mut BTreeMap<String, ParsedUnit>,
        visiting: &mut Vec<String>,
        visited: &mut HashSet<String>,
        topo_order: &mut Vec<String>,
        diags: &mut Vec<(String, Diag)>,
        import_span: Span,
        importer: &str,
    ) where
        F: FnMut(&str) -> Option<String>,
    {
        if visited.contains(unit_name) {
            return;
        }
        if let Some(pos) = visiting.iter().position(|u| u == unit_name) {
            let mut cycle = visiting[pos..].to_vec();
            cycle.push(unit_name.to_string());
            diags.push((
                importer.to_string(),
                Diag::error(
                    "E0440",
                    format!("cyclic import detected: {}", cycle.join(" -> ")),
                    import_span,
                ),
            ));
            return;
        }

        let Some(src) = loader(unit_name) else {
            diags.push((
                importer.to_string(),
                Diag::error(
                    "E0443",
                    format!("imported unit '{unit_name}' not found"),
                    import_span,
                ),
            ));
            return;
        };

        visiting.push(unit_name.to_string());

        let lex_out = lexer::lex(&src, interner);
        for d in lex_out.diags {
            diags.push((unit_name.to_string(), d));
        }
        let parse_out = parser::parse(lex_out.tokens);
        for d in parse_out.diags {
            diags.push((unit_name.to_string(), d));
        }
        let (program, cfg_diags) = parser::apply_cfg(parse_out.program, interner);
        for d in cfg_diags {
            diags.push((unit_name.to_string(), d));
        }

        // Check `module X;` matches unit stem (E0443) & collect `import`
        let mut imports: Vec<(String, Span)> = Vec::new();
        let mut seen_imp: HashSet<String> = HashSet::new();
        for decl in &program.decls {
            match decl {
                Decl::Module { name, span } => {
                    let mod_name = interner.resolve(*name);
                    if mod_name != unit_name {
                        diags.push((
                            unit_name.to_string(),
                            Diag::error(
                                "E0443",
                                format!(
                                    "module name '{mod_name}' does not match file stem '{unit_name}'"
                                ),
                                *span,
                            ),
                        ));
                    }
                }
                Decl::Import { modules, span } => {
                    for &m in modules {
                        let mname = interner.resolve(m).to_string();
                        if seen_imp.insert(mname.clone()) {
                            imports.push((mname, *span));
                        }
                    }
                }
                _ => {}
            }
        }

        // Deterministic traversal order (sorted by unit name)
        imports.sort_by(|a, b| a.0.cmp(&b.0));
        let imp_names: Vec<String> = imports.iter().map(|(n, _)| n.clone()).collect();

        for (dep, sp) in imports {
            dfs(
                &dep,
                loader,
                interner,
                parsed,
                visiting,
                visited,
                topo_order,
                diags,
                sp,
                unit_name,
            );
        }

        visiting.pop();
        visited.insert(unit_name.to_string());
        parsed.insert(
            unit_name.to_string(),
            ParsedUnit {
                name: unit_name.to_string(),
                program,
                imports: imp_names,
            },
        );
        topo_order.push(unit_name.to_string());
    }

    dfs(
        root_name,
        loader,
        &mut interner,
        &mut parsed,
        &mut visiting,
        &mut visited,
        &mut topo_order,
        &mut diags,
        Span::default(),
        root_name,
    );

    if diags.iter().any(|(_, d)| d.severity == Severity::Error) {
        return ProjectOutput {
            units: Vec::new(),
            source_maps: HashMap::new(),
            unit_deps: HashMap::new(),
            c_headers: HashMap::new(),
            diags,
        };
    }

    // Owner unit for each @pub struct, used to route cross-unit
    // monomorphization requests to the defining unit.
    let mut pub_struct_owner: HashMap<crate::span::Sym, String> = HashMap::new();
    for uname in &topo_order {
        for decl in &parsed[uname].program.decls {
            if let Decl::Struct(s) = decl {
                if s.attrs
                    .iter()
                    .any(|a| interner.resolve(a.name) == "pub")
                {
                    pub_struct_owner
                        .entry(s.name)
                        .or_insert_with(|| uname.clone());
                }
            }
        }
    }

    // Typecheck in topological order, iterating until cross-unit
    // monomorphization requests are instantiated in their owner units.
    let mut seeds: HashMap<String, MonoSeeds> = HashMap::new();
    let mut checked_map: HashMap<String, CheckedProgram> = HashMap::new();
    let mut imported_map: HashMap<String, ImportedUnit> = HashMap::new();
    for _round in 0..16 {
        imported_map.clear();
        let mut round_checked: HashMap<String, CheckedProgram> = HashMap::new();
        for uname in &topo_order {
            let pu = &parsed[uname];
            let mut ctx_imports = HashMap::new();
            for dep in &pu.imports {
                if let Some(iu) = imported_map.get(dep) {
                    ctx_imports.insert(dep.clone(), iu.clone());
                }
            }
            let seed = seeds.get(uname).cloned().unwrap_or_default();
            let mut seeded_struct_monos: Vec<_> =
                seed.struct_monos.into_iter().collect();
            seeded_struct_monos.sort_by_key(|k| {
                (k.base.0, k.const_args.clone(), format!("{:?}", k.type_args))
            });
            let mut seeded_mono_methods: Vec<_> =
                seed.mono_methods.into_iter().collect();
            seeded_mono_methods.sort_by_key(|k| {
                (
                    k.base.0,
                    k.method.0,
                    k.const_args.clone(),
                    format!("{:?}", k.type_args),
                    format!("{:?}", k.method_args),
                )
            });
            let mut seeded_func_monos: Vec<_> =
                seed.func_monos.into_iter().collect();
            seeded_func_monos.sort_by_key(|k| {
                (k.name.0, format!("{:?}", k.type_args))
            });
            let ctx = UnitContext {
                unit_name: uname.clone(),
                is_root: uname == root_name,
                imports: ctx_imports,
                seeded_struct_monos,
                seeded_mono_methods,
                seeded_func_monos,
            };

            let checked = typecheck::check_with_context(&pu.program, &interner, &ctx);
            let iu = build_imported_unit(uname, pu, &checked);
            imported_map.insert(uname.clone(), iu);
            round_checked.insert(uname.clone(), checked);
        }

        let mut next = seeds.clone();
        let mut changed = false;
        for uname in &topo_order {
            let pu = &parsed[uname];
            let local_structs: HashSet<crate::span::Sym> = pu
                .program
                .decls
                .iter()
                .filter_map(|d| match d {
                    Decl::Struct(s) => Some(s.name),
                    _ => None,
                })
                .collect();
            let checked = &round_checked[uname];
            for mono in &checked.struct_monos {
                if local_structs.contains(&mono.base) {
                    continue;
                }
                if let Some(owner) = pub_struct_owner.get(&mono.base) {
                    if owner != uname {
                        if next
                            .entry(owner.clone())
                            .or_default()
                            .struct_monos
                            .insert(StructMonoKey {
                                base: mono.base,
                                type_args: mono.type_args.clone(),
                                const_args: mono.args.clone(),
                            })
                        {
                            changed = true;
                        }
                    }
                }
            }
            for inst in &checked.mono_method_instances {
                if local_structs.contains(&inst.base) {
                    continue;
                }
                if let Some(owner) = pub_struct_owner.get(&inst.base) {
                    if owner != uname {
                        if next
                            .entry(owner.clone())
                            .or_default()
                            .mono_methods
                            .insert(MonoMethodKey {
                                base: inst.base,
                                method: inst.method,
                                type_args: inst.type_args.clone(),
                                const_args: inst.const_args.clone(),
                                method_args: inst.method_args.clone(),
                            })
                        {
                            changed = true;
                        }
                    }
                }
            }
            for (owner, key) in &checked.requested_func_monos {
                if owner != uname
                    && next
                        .entry(owner.clone())
                        .or_default()
                        .func_monos
                        .insert(key.clone())
                {
                    changed = true;
                }
            }
        }
        checked_map = round_checked;
        seeds = next;
        if !changed {
            break;
        }
    }

    // Collect diagnostics in topological order and enforce global public
    // mangled-name uniqueness (U2, E0444).
    let mut global_pub_mangled: HashMap<String, String> = HashMap::new(); // lower(mangled) -> unit_name
    let mut emitted_units: Vec<(String, String)> = Vec::new();
    let mut source_maps: HashMap<String, emit::SourceMap> = HashMap::new();
    let mut unit_deps: HashMap<String, Vec<String>> = HashMap::new();
    let mut c_headers: HashMap<String, String> = HashMap::new();
    for uname in &topo_order {
        let pu = &parsed[uname];
        let checked = &checked_map[uname];
        for d in &checked.diags {
            diags.push((uname.clone(), d.clone()));
        }
        for decl in &pu.program.decls {
            match decl {
                Decl::Struct(s) if checked.pub_names.contains(&s.name) => {
                    let mangled = format!("T{}", interner.resolve(s.name)).to_ascii_lowercase();
                    if let Some(prev_unit) = global_pub_mangled.get(&mangled) {
                        if prev_unit != uname {
                            diags.push((
                                uname.clone(),
                                Diag::error(
                                    "E0444",
                                    format!(
                                        "public struct '{}' collides with symbol in unit '{prev_unit}'",
                                        interner.resolve(s.name)
                                    ),
                                    s.span,
                                ),
                            ));
                        }
                    } else {
                        global_pub_mangled.insert(mangled, uname.clone());
                    }
                }
                Decl::Enum(e) if checked.pub_names.contains(&e.name) => {
                    let mangled = format!("T{}", interner.resolve(e.name)).to_ascii_lowercase();
                    if let Some(prev_unit) = global_pub_mangled.get(&mangled) {
                        if prev_unit != uname {
                            diags.push((
                                uname.clone(),
                                Diag::error(
                                    "E0444",
                                    format!(
                                        "public enum '{}' collides with symbol in unit '{prev_unit}'",
                                        interner.resolve(e.name)
                                    ),
                                    e.span,
                                ),
                            ));
                        }
                    } else {
                        global_pub_mangled.insert(mangled, uname.clone());
                    }
                }
                Decl::Func(f) if checked.pub_names.contains(&f.name) => {
                    let fname_str = interner.resolve(f.name);
                    let mangled = mangle_pascal_ident(fname_str);
                    let lower = mangled.to_ascii_lowercase();
                    if let Some(prev_unit) = global_pub_mangled.get(&lower) {
                        if prev_unit != uname {
                            diags.push((
                                uname.clone(),
                                Diag::error(
                                    "E0444",
                                    format!(
                                        "public function '{fname_str}' collides with symbol in unit '{prev_unit}'"
                                    ),
                                    f.span,
                                ),
                            ));
                        }
                    } else {
                        global_pub_mangled.insert(lower, uname.clone());
                    }
                }
                _ => {}
            }
        }
    }

    if emit_code && !diags.iter().any(|(_, d)| d.severity == Severity::Error) {
        let mut unit_irs = Vec::new();
        for uname in &topo_order {
            let pu = &parsed[uname];
            let checked = &checked_map[uname];
            unit_irs.push(crate::lower::lower(&pu.name, &pu.program, checked, &interner));
        }
        let unit_irs = crate::lower::link_project(unit_irs);
        for unit_ir in &unit_irs {
            let opts = EmitOptions {
                use_visibility: true,
            };
            let out = emit::emit_with_source_map(unit_ir, &interner, &opts);
            emitted_units.push((unit_ir.name.clone(), out.code));
            source_maps.insert(unit_ir.name.clone(), out.source_map);
            let mut deps: Vec<String> = Vec::new();
            for dep in unit_ir.imports.iter().chain(unit_ir.alias_uses.iter()) {
                if !deps.contains(dep) {
                    deps.push(dep.clone());
                }
            }
            unit_deps.insert(unit_ir.name.clone(), deps);
            c_headers.insert(
                unit_ir.name.clone(),
                crate::header::emit_c_header_body(unit_ir, &interner),
            );
        }
    }

    ProjectOutput {
        units: emitted_units,
        source_maps,
        unit_deps,
        c_headers,
        diags,
    }
}

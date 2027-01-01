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
    self, EffectSet, FnKey, ImportedFunc, ImportedUnit, UnitContext,
};

pub struct ProjectOutput {
    pub units: Vec<(String, String)>, // (unit_name, emitted_pascal) in topological order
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

        // Check `module X;` matches unit stem (E0443) & collect `import`
        let mut imports: Vec<(String, Span)> = Vec::new();
        let mut seen_imp: HashSet<String> = HashSet::new();
        for decl in &parse_out.program.decls {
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
                program: parse_out.program,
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
            diags,
        };
    }

    // Typecheck in topological order & enforce global public mangled-name uniqueness (U2, E0444)
    let mut imported_map: HashMap<String, ImportedUnit> = HashMap::new();
    let mut global_pub_mangled: HashMap<String, String> = HashMap::new(); // lower(mangled) -> unit_name
    let mut emitted_units: Vec<(String, String)> = Vec::new();
    // Structural type aliases (Result/Optional/Span/...) must have a single
    // FPC declaration across units, otherwise identical source types become
    // distinct Pascal types. The first unit that needs an alias owns it;
    // later units reference the owner's declaration and add it to `uses`.
    let mut alias_provider: HashMap<String, String> = HashMap::new();

    for uname in &topo_order {
        let pu = &parsed[uname];
        let mut ctx_imports = HashMap::new();
        for dep in &pu.imports {
            if let Some(iu) = imported_map.get(dep) {
                ctx_imports.insert(dep.clone(), iu.clone());
            }
        }
        let ctx = UnitContext {
            unit_name: uname.clone(),
            is_root: uname == root_name,
            imports: ctx_imports,
        };

        let checked = typecheck::check_with_context(&pu.program, &interner, &ctx);
        for d in &checked.diags {
            diags.push((uname.clone(), d.clone()));
        }

        // Build ImportedUnit for downstream dependents & check U2 (E0444)
        let mut iu = ImportedUnit {
            name: uname.clone(),
            ..Default::default()
        };
        iu.priv_names = checked.priv_names.clone();

        for decl in &pu.program.decls {
            match decl {
                Decl::Const { name, .. } if checked.pub_names.contains(name) => {
                    if let Some(ty) = checked.global_types.get(name) {
                        iu.pub_globals.insert(*name, ty.clone());
                    }
                }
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
                    if let Some(edef) = checked.enums.get(&e.name) {
                        iu.pub_enums.insert(e.name, edef.clone());
                    }
                }
                Decl::Interface(i) if checked.pub_names.contains(&i.name) => {
                    if let Some(idef) = checked.interfaces.get(&i.name) {
                        iu.pub_interfaces.insert(i.name, idef.clone());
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
                        iu.pub_funcs.insert(
                            f.name,
                            ImportedFunc {
                                name: f.name,
                                mangled_name: sig.mangled_name.clone(),
                                params: sig.params.clone(),
                                ret: sig.ret.clone(),
                                is_realtime: sig.is_realtime,
                                effects: eff,
                            },
                        );
                    }
                }
            }
        }

        imported_map.insert(uname.clone(), iu);

        if emit_code && !diags.iter().any(|(_, d)| d.severity == Severity::Error) {
            let own_aliases = emit::type_alias_names(&pu.program, &checked, &interner);
            let mut skip_type_aliases: HashSet<String> = HashSet::new();
            let mut extra_uses: Vec<String> = Vec::new();
            for alias in &own_aliases {
                if let Some(provider) = alias_provider.get(alias) {
                    skip_type_aliases.insert(alias.clone());
                    if provider != uname && !pu.imports.contains(provider) && !extra_uses.contains(provider) {
                        extra_uses.push(provider.clone());
                    }
                }
            }
            for alias in &own_aliases {
                if !skip_type_aliases.contains(alias) {
                    alias_provider.insert(alias.clone(), uname.clone());
                }
            }
            let opts = EmitOptions {
                imports: pu.imports.clone(),
                use_visibility: true,
                skip_type_aliases,
                extra_uses,
            };
            let pas = emit::emit_with_options(&pu.name, &pu.program, &checked, &interner, &opts);
            emitted_units.push((pu.name.clone(), pas));
        }
    }

    ProjectOutput {
        units: emitted_units,
        diags,
    }
}

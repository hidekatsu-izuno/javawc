//! Source-module discovery shared by JavaCompiler.run and CompilationTask.
use super::super::filesystem::compiler_modified;
use super::*;
use file_manager::join;
use javawc::java::compiler::{
    syntax::{self, Directive, UnitDeclaration},
    tokenize,
};
use std::collections::HashSet;

pub(super) struct Batch {
    pub classes: Vec<ClassOutput>,
    pub modules: Vec<String>,
    pub explicit: usize,
    pub paths: Vec<String>,
}

#[derive(Debug)]
pub(super) struct Diagnostic {
    pub path: String,
    pub location: (i32, i64, i64, i64, i64),
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.path)
    }
}

struct Candidate {
    module: String,
    path: String,
}

impl Candidate {
    fn read(&self, runtime: &Runtime, release: i32, encoding: Encoding) -> anyhow::Result<Vec<u16>> {
        let bytes = read_bytes(
            runtime,
            &self.path.encode_utf16().collect::<Vec<_>>(),
            release,
        )
        .map_err(|error| anyhow::anyhow!("cannot read {}: {error:?}", self.path))?;
        decode_source(&bytes, encoding, &self.path)
    }
}

fn dependencies(text: &[u16], version: JavaVersion) -> Vec<String> {
    let tokens = tokenize(text, version);
    let Ok(tree) = syntax::parse_compilation_unit(&tokens) else {
        return Vec::new();
    };
    let UnitDeclaration::Modular(module) = tree.declaration else {
        return Vec::new();
    };
    module
        .directives
        .iter()
        .filter_map(|directive| {
            let Directive::Requires { module, .. } = &directive.directive else {
                return None;
            };
            Some(
                module
                    .iter()
                    .map(|part| part.text.as_str())
                    .collect::<Vec<_>>()
                    .join("."),
            )
        })
        .collect()
}

pub(super) fn compile(
    runtime: &Runtime,
    arguments: &Arguments<'_>,
    class_path: &mut ClassPath,
    inputs: &[SourceFile<'_>],
    names: &[String],
    roots: &modules::SourceRoots,
    output: Option<&str>,
) -> anyhow::Result<Batch> {
    let release = i32::from(arguments.options.compiler_release.release());
    validate_modules(names, arguments.target, output)?;
    let mut modules = names.to_vec();
    let mut pending = modules.clone();
    let mut visited = HashSet::new();
    let mut implicit = Vec::new();
    let mut candidates = Vec::new();
    let mut prior = Vec::new();
    while let Some(name) = pending.pop() {
        let Some(paths) = roots.get(&name) else {
            continue;
        };
        if !visited.insert(name.clone()) {
            continue;
        }
        anyhow::ensure!(
            modules::valid_name(&name, release),
            "invalid source module {name}"
        );
        prior.push(name.clone());
        let descriptor = names.iter().zip(inputs).find_map(|(owner, file)| {
            (owner == &name && file.file_name == "module-info.java").then_some(file.text)
        });
        if let Some(text) = descriptor {
            pending.extend(dependencies(text, arguments.source));
        }
        let mut found = descriptor.is_some();
        for root in paths {
            for path in file_manager::source_files(runtime, root, release)? {
                let relative = path
                    .strip_prefix(root.trim_end_matches('/'))
                    .unwrap_or(&path)
                    .trim_start_matches('/')
                    .trim_end_matches(".java");
                let dest = join(
                    output.unwrap_or_default(),
                    &format!("{name}/{relative}.class"),
                );
                let current = matches!((compiler_modified(runtime,&path,release),compiler_modified(runtime,&dest,release)),
                    (Some(source),Some(class)) if source <= class);
                if relative == "module-info" {
                    if found {
                        continue;
                    }
                    found = true;
                    let candidate = Candidate {
                        path,
                        module: name.clone(),
                    };
                    let text = candidate.read(runtime, release, arguments.encoding)?;
                    pending.extend(dependencies(&text, arguments.source));
                    if !current {
                        modules.push(name.clone());
                        implicit.push((candidate, text));
                    }
                } else if !current && relative != "package-info" {
                    class_path.index_source(&name, relative.replace('/', "."), candidates.len());
                    candidates.push(Candidate {
                        path,
                        module: name.clone(),
                    });
                }
            }
        }
    }
    let mut previous = arguments.selected_modules.clone();
    previous.extend(prior.iter().map(String::as_str));
    load_previous_modules(
        runtime,
        release,
        arguments.target,
        &previous,
        output,
        class_path,
    )?;
    // Resolution can discover another dependency in an implicitly loaded
    // source. Each indexed candidate is requested at most once.
    loop {
        let files = inputs
            .iter()
            .map(|file| SourceFile {
                file_name: file.file_name,
                text: file.text,
            })
            .chain(implicit.iter().map(|(file, text)| SourceFile {
                file_name: file_name(&file.path),
                text,
            }))
            .collect::<Vec<_>>();
        let result = emit::compile_with_levels(
            &files,
            arguments.source,
            arguments.target,
            class_path,
            arguments.options,
            &modules,
        );
        let requests = class_path.take_source_requests();
        if requests.is_empty() {
            // Compute offsets while the implicit UTF-16 source is still available.
            let classes = result.map_err(|error| {
                let location = diagnostic_location(&error, &files);
                let Some((file, _)) = (location.0 as usize)
                    .checked_sub(inputs.len())
                    .and_then(|index| implicit.get(index))
                else {
                    return error;
                };
                error.context(Diagnostic { path: file.path.clone(), location })
            })?;
            return Ok(Batch {
                classes,
                paths: implicit.into_iter().map(|(file, _)| file.path).collect(),
                modules,
                explicit: inputs.len(),
            });
        }
        for index in requests {
            let candidate = &candidates[index];
            let text = candidate.read(runtime, release, arguments.encoding)?;
            modules.push(candidate.module.clone());
            implicit.push((
                Candidate {
                    module: candidate.module.clone(),
                    path: candidate.path.clone(),
                },
                text,
            ));
        }
    }
}

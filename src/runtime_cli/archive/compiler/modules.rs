//! Module locations in the Rust standard Java file manager.

use std::{
    collections::HashMap,
    io::Cursor,
    sync::{Arc, Mutex},
};

use javawc::{
    java::{
        JavaVersion,
        binary_archive::BinaryArchive,
        compiler::{
            classpath::ClassPath,
            platform,
            syntax::{self, UnitDeclaration},
            tokenize,
        },
        source_version::NameQuery,
    },
    wasm::archive_runtime::{Import, MODULE, compiler_modules as abi},
};
use wasmtime::{
    ArrayRef, ArrayRefPre, Caller, ExternRef, Linker, Result, Rooted, StructRef, Val, WeakGcRef,
    error::Context,
};
use wasmtime_wasi::p2::bindings::filesystem::types::{DescriptorType, ErrorCode};

use super::{
    super::{
        filesystem::{compiler_directory_entries, compiler_file_type},
        object::{Payload, PayloadAllocator},
    },
    GuestArray, Runtime, char_array,
    file_manager::{absolute, join},
    guest_strings, java_version, read_bytes, units,
};

type ModuleTable = Arc<Mutex<HashMap<String, Scope>>>;
type ModuleObject = Rooted<StructRef>;

#[derive(Default)]
struct Scope {
    groups: Vec<Vec<Module>>,
    explicit: Vec<Module>,
    output: bool,
}

struct Module {
    display: String,
    name: String,
    paths: Vec<String>,
    system: bool,
    object: Option<WeakGcRef>,
}

pub(super) fn binary_module_entries(
    runtime: &Runtime,
    paths: &[String],
    version: JavaVersion,
) -> anyhow::Result<Vec<(String, String)>> {
    let groups = discover(runtime, "MODULE_PATH", abi::BINARY_PATH, paths, version)?;
    let mut seen = std::collections::HashSet::new();
    let mut entries = Vec::new();
    for group in groups {
        let mut names = std::collections::HashSet::new();
        for module in group {
            anyhow::ensure!(
                names.insert(module.name.clone()),
                "duplicate module {} on a module path entry",
                module.name
            );
            if seen.insert(module.name.clone()) {
                entries.push((
                    module.name,
                    module
                        .paths
                        .into_iter()
                        .next()
                        .expect("discovered binary path"),
                ));
            }
        }
    }
    Ok(entries)
}

impl Module {
    fn new(display: String, name: String, paths: Vec<String>) -> Self {
        Self {
            display,
            name,
            paths,
            system: false,
            object: None,
        }
    }

    fn matches_file(&self, runtime: &Runtime, path: &str, member: bool) -> bool {
        self.paths.iter().any(|root| {
            let root = absolute(runtime, root);
            if member {
                path == root
            } else {
                path.strip_prefix(root.trim_end_matches('/'))
                    .is_some_and(|suffix| suffix.starts_with('/'))
            }
        })
    }
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::NewJavaCompilerModuleTable.name(),
        |mut caller: Caller<'_, T>| ExternRef::new(&mut caller, ModuleTable::default()),
    )?;
    linker.func_wrap(
        MODULE,
        Import::ResetJavaCompilerModules.name(),
        |mut caller: Caller<'_, T>, cache: Rooted<ExternRef>, parent: GuestArray| {
            let name = text(&mut caller, &parent)?;
            table(&caller, &cache)?
                .lock()
                .expect("compiler modules")
                .remove(&name);
            Ok(())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ResolveJavaCompilerModules.name(),
        move |mut caller: Caller<'_, T>,
              cache: Rooted<ExternRef>,
              parent: GuestArray,
              kind: i32,
              roots: Option<GuestArray>,
              operation: i32,
              input: Option<GuestArray>,
              paths: Option<GuestArray>,
              release: i32,
              array: GuestArray,
              string: ModuleObject,
              location: ModuleObject| {
            let cache = table(&caller, &cache)?;
            let mut scopes = cache.lock().expect("compiler modules");
            let name = text(&mut caller, &parent)?;
            let roots = path_list(&mut caller, roots)?;
            let input = input.map(|input| text(&mut caller, &input)).transpose()?;
            let paths = path_list(&mut caller, paths)?;
            let version = java_version(release)?;
            let kind = if kind == abi::OUTPUT {
                abi::OUTPUT
            } else if name == "MODULE_SOURCE_PATH" {
                abi::SOURCE_PATH
            } else {
                abi::BINARY_PATH
            };
            let request = Request {
                parent: &name,
                kind,
                roots: &roots,
                operation,
                input: input.as_deref(),
                paths,
                version,
            };
            let plan = match request.plan(runtime(caller.data_mut()), &mut scopes) {
                Ok(plan) => plan,
                Err((status, message)) => {
                    let message = char_array(&mut caller, &parent, message.encode_utf16())?;
                    return Ok((status, Some(message), None));
                }
            };
            if matches!(plan, Plan::None) {
                return Ok((0, None, None));
            }
            let templates = Templates::new(&mut caller, parent, &array, &string, &location)?;
            let result = templates.render(
                &mut caller,
                scopes.get_mut(&name).expect("module scope"),
                plan,
            )?;
            Ok((0, None, Some(result)))
        },
    )?;
    Ok(())
}

fn table<T>(caller: &Caller<'_, T>, token: &Rooted<ExternRef>) -> Result<ModuleTable> {
    token
        .data(caller)?
        .and_then(|data| data.downcast_ref::<ModuleTable>())
        .cloned()
        .context("invalid compiler module table")
}

fn text<T>(caller: &mut Caller<'_, T>, chars: &GuestArray) -> Result<String> {
    Ok(String::from_utf16_lossy(&units(caller, chars)?))
}

fn path_list<T>(caller: &mut Caller<'_, T>, paths: Option<GuestArray>) -> Result<Vec<String>> {
    let Some(paths) = paths else {
        return Ok(Vec::new());
    };
    Ok(guest_strings(caller, &paths)?
        .iter()
        .map(|path| String::from_utf16_lossy(path))
        .collect())
}

#[derive(Clone, Copy)]
enum Index {
    Explicit(usize),
    Discovered(usize, usize),
}

enum Plan {
    None,
    One(Index),
    List,
    Update(Index),
}

impl Scope {
    fn find(&self, mut matches: impl FnMut(&Module) -> bool) -> Option<Index> {
        if let Some(index) = self.explicit.iter().position(&mut matches) {
            return Some(Index::Explicit(index));
        }
        self.groups.iter().enumerate().find_map(|(group, modules)| {
            modules
                .iter()
                .position(&mut matches)
                .map(|index| Index::Discovered(group, index))
        })
    }

    fn at(&self, index: Index) -> &Module {
        match index {
            Index::Explicit(index) => &self.explicit[index],
            Index::Discovered(group, index) => &self.groups[group][index],
        }
    }

    fn at_mut(&mut self, index: Index) -> &mut Module {
        match index {
            Index::Explicit(index) => &mut self.explicit[index],
            Index::Discovered(group, index) => &mut self.groups[group][index],
        }
    }
}

struct Request<'a> {
    parent: &'a str,
    kind: i32,
    roots: &'a [String],
    operation: i32,
    input: Option<&'a str>,
    paths: Vec<String>,
    version: JavaVersion,
}

impl Request<'_> {
    fn plan(
        self,
        runtime: &Runtime,
        scopes: &mut HashMap<String, Scope>,
    ) -> std::result::Result<Plan, (i32, String)> {
        let io = |error: anyhow::Error| (abi::IO_ERROR, format!("{error:#}"));
        let release = i32::from(self.version.release());
        let output = self.kind == abi::OUTPUT;
        if !scopes.contains_key(self.parent) {
            let groups =
                discover(runtime, self.parent, self.kind, self.roots, self.version).map_err(io)?;
            scopes.insert(
                self.parent.to_owned(),
                Scope {
                    groups,
                    output,
                    ..Scope::default()
                },
            );
        }
        let scope = scopes.get_mut(self.parent).expect("module scope");
        let input = self.input.unwrap_or_default();
        match self.operation {
            abi::LIST => Ok(Plan::List),
            abi::FIND_FILE | abi::FIND_ARCHIVE => {
                let archive = self.operation == abi::FIND_ARCHIVE;
                let path = absolute(runtime, input);
                Ok(scope
                    .find(|module| module.matches_file(runtime, &path, archive))
                    .map_or(Plan::None, Plan::One))
            }
            abi::FIND_SYSTEM_FILE => Ok(scope
                .find(|module| module.system && input.strip_prefix("jrt:/") == Some(&module.name))
                .map_or(Plan::None, Plan::One)),
            abi::FIND_NAME | abi::SET => {
                let existing = scope.find(|module| module.name == input);
                if self.operation == abi::FIND_NAME {
                    if let Some(index) = existing {
                        return Ok(Plan::One(index));
                    }
                    if !output || self.roots.is_empty() {
                        return Ok(Plan::None);
                    }
                    if !valid_name(input, release) {
                        return Err((abi::BAD_PATH, "invalid Java module name".into()));
                    }
                    let path = join(&self.roots[0], input);
                    if scope.groups.is_empty() {
                        scope.groups.push(Vec::new());
                    }
                    let group = &mut scope.groups[0];
                    let index = group.len();
                    group.push(Module::new(
                        format!("{}[{input}]", self.parent),
                        input.to_owned(),
                        vec![path],
                    ));
                    return Ok(Plan::One(Index::Discovered(0, index)));
                }
                if !valid_name(input, release) {
                    return Err((abi::BAD_PATH, "invalid Java module name".into()));
                }
                if output && self.paths.len() != 1 {
                    return Err((
                        abi::BAD_PATH,
                        "output module location requires exactly one path".into(),
                    ));
                }
                for path in &self.paths {
                    match compiler_file_type(runtime, path, release) {
                        Ok(DescriptorType::Directory) => {}
                        _ => {
                            return Err((
                                abi::IO_ERROR,
                                format!("module location is not a directory: {path}"),
                            ));
                        }
                    }
                }
                // Preserve the Java object returned for this module if its location is overridden.
                let index = match existing {
                    Some(Index::Explicit(index)) => Index::Explicit(index),
                    Some(Index::Discovered(group, index)) => {
                        let module = scope.groups[group].remove(index);
                        scope.explicit.push(module);
                        Index::Explicit(scope.explicit.len() - 1)
                    }
                    None => {
                        scope.explicit.push(Module::new(
                            format!("{}[{input}]", self.parent),
                            input.to_owned(),
                            Vec::new(),
                        ));
                        Index::Explicit(scope.explicit.len() - 1)
                    }
                };
                let module = scope.at_mut(index);
                module.paths = self.paths;
                module.system = false;
                Ok(Plan::Update(index))
            }
            _ => Err((abi::BAD_PATH, "invalid compiler module operation".into())),
        }
    }
}

struct Templates {
    chars: GuestArray,
    array: ArrayRefPre,
    string: PayloadAllocator,
    location: PayloadAllocator,
}

impl Templates {
    fn new<T>(
        caller: &mut Caller<'_, T>,
        chars: GuestArray,
        array: &GuestArray,
        string: &ModuleObject,
        location: &ModuleObject,
    ) -> Result<Self> {
        let array_type = array.ty(&*caller)?;
        let string_type = string.ty(&*caller)?;
        let location_type = location.ty(&*caller)?;
        Ok(Self {
            chars,
            array: ArrayRefPre::new(&mut *caller, array_type),
            string: PayloadAllocator::new(&mut *caller, string_type),
            location: PayloadAllocator::new(&mut *caller, location_type),
        })
    }

    fn string<T>(&self, caller: &mut Caller<'_, T>, text: &str) -> Result<Val> {
        let chars = char_array(caller, &self.chars, text.encode_utf16())?;
        let value = PayloadAllocator::allocate(
            caller,
            &self.string,
            &[Val::AnyRef(Some(chars.to_anyref()))],
        )?;
        Ok(Val::AnyRef(Some(value.to_anyref())))
    }

    fn paths<T>(&self, caller: &mut Caller<'_, T>, module: &Module) -> Result<Val> {
        if module.system {
            return Ok(Val::AnyRef(None));
        }
        let paths = module
            .paths
            .iter()
            .map(|path| self.string(caller, path))
            .collect::<Result<Vec<_>>>()?;
        let paths = ArrayRef::new_fixed(caller, &self.array, &paths)?;
        Ok(Val::AnyRef(Some(paths.to_anyref())))
    }

    fn existing<T>(
        &self,
        caller: &mut Caller<'_, T>,
        module: &Module,
    ) -> Result<Option<ModuleObject>> {
        let Some(weak) = module.object.as_ref() else {
            return Ok(None);
        };
        let Some(object) = weak.upgrade(&mut *caller)? else {
            return Ok(None);
        };
        Ok(Some(object.unwrap_struct(caller)?))
    }

    fn location<T>(
        &self,
        caller: &mut Caller<'_, T>,
        scope: &mut Scope,
        index: Index,
    ) -> Result<Val> {
        if let Some(object) = self.existing(caller, scope.at(index))? {
            return Ok(Val::AnyRef(Some(object.to_anyref())));
        }
        let output = i32::from(scope.output);
        let module = scope.at_mut(index);
        let fields = [
            self.string(caller, &module.display)?,
            self.string(caller, &module.name)?,
            self.paths(caller, module)?,
            Val::I32(output),
        ];
        let object = PayloadAllocator::allocate(&mut *caller, &self.location, &fields)?.to_anyref();
        module.object = Some(WeakGcRef::new(caller, object)?);
        Ok(Val::AnyRef(Some(object)))
    }

    fn render<T>(
        &self,
        caller: &mut Caller<'_, T>,
        scope: &mut Scope,
        plan: Plan,
    ) -> Result<GuestArray> {
        let mut result = Vec::new();
        match plan {
            Plan::None => {}
            Plan::One(index) => result.push(self.location(caller, scope, index)?),
            Plan::Update(index) => {
                if let Some(object) = self.existing(caller, scope.at(index))? {
                    let paths = self.paths(caller, scope.at(index))?;
                    object.set_payload_field(&mut *caller, 2, paths)?;
                }
            }
            Plan::List => {
                for index in 0..scope.explicit.len() {
                    result.push(self.location(caller, scope, Index::Explicit(index))?);
                }
                if !scope.explicit.is_empty() && !scope.output {
                    result.push(Val::AnyRef(None));
                }
                for group in 0..scope.groups.len() {
                    for index in 0..scope.groups[group].len() {
                        // Explicit locations take precedence over discovered locations of the same name.
                        let name = &scope.groups[group][index].name;
                        if !scope.explicit.iter().any(|module| module.name == *name) {
                            result.push(self.location(
                                caller,
                                scope,
                                Index::Discovered(group, index),
                            )?);
                        }
                    }
                    if !scope.output {
                        result.push(Val::AnyRef(None));
                    }
                }
                if scope.output {
                    result.push(Val::AnyRef(None));
                }
            }
        }
        ArrayRef::new_fixed(caller, &self.array, &result)
    }
}

fn discover(
    runtime: &Runtime,
    parent: &str,
    kind: i32,
    paths: &[String],
    version: JavaVersion,
) -> anyhow::Result<Vec<Vec<Module>>> {
    if parent == "SYSTEM_MODULES" && paths.is_empty() {
        let mut names: Vec<_> = platform::modules(version).collect();
        names.sort_unstable();
        return Ok(vec![
            names
                .into_iter()
                .map(|name| {
                    let mut module =
                        Module::new(format!("{parent}[{name}]"), name.into(), Vec::new());
                    module.system = true;
                    module
                })
                .collect(),
        ]);
    }
    let release = i32::from(version.release());
    let mut groups = Vec::new();
    for (index, path) in paths.iter().enumerate() {
        let mut group = Vec::new();
        if kind == abi::OUTPUT {
            for child in directory_children(runtime, path, release)? {
                let name = file_name(&child).to_owned();
                if directory(runtime, &child, release)? && valid_name(&name, release) {
                    group.push(Module::new(format!("{parent}[{name}]"), name, vec![child]));
                }
            }
        } else if let Some(name) = declared_name(runtime, path, kind, version)? {
            group.push(Module::new(
                format!("{parent}[{index}:{name}]"),
                name,
                vec![path.clone()],
            ));
        } else if directory(runtime, path, release)? {
            for child in directory_children(runtime, path, release)? {
                if let Some(name) = declared_name(runtime, &child, kind, version)? {
                    let child_index = group.len();
                    let display = if kind == abi::SOURCE_PATH {
                        format!("{parent}[{name}]")
                    } else {
                        format!("{parent}[{index}.{child_index}:{name}]")
                    };
                    group.push(Module::new(display, name, vec![child]));
                }
            }
        }
        groups.push(group);
    }
    Ok(groups)
}

fn directory(runtime: &Runtime, path: &str, release: i32) -> anyhow::Result<bool> {
    match compiler_file_type(runtime, path, release) {
        Ok(kind) => Ok(kind == DescriptorType::Directory),
        Err(ErrorCode::NoEntry | ErrorCode::NotDirectory) => Ok(false),
        Err(error) => anyhow::bail!("cannot examine {path}: {error:?}"),
    }
}

fn directory_children(runtime: &Runtime, path: &str, release: i32) -> anyhow::Result<Vec<String>> {
    let mut entries = match compiler_directory_entries(runtime, path, release) {
        Ok(entries) => entries,
        Err(ErrorCode::NoEntry | ErrorCode::NotDirectory) => return Ok(Vec::new()),
        Err(error) => anyhow::bail!("cannot list {path}: {error:?}"),
    };
    entries.sort_by(|first, second| first.name.cmp(&second.name));
    Ok(entries
        .into_iter()
        .map(|entry| join(path, &entry.name))
        .collect())
}

fn declared_name(
    runtime: &Runtime,
    path: &str,
    kind: i32,
    version: JavaVersion,
) -> anyhow::Result<Option<String>> {
    let release = i32::from(version.release());
    let file_type = match compiler_file_type(runtime, path, release) {
        Ok(kind) => kind,
        Err(ErrorCode::NoEntry | ErrorCode::NotDirectory) => return Ok(None),
        Err(error) => anyhow::bail!("cannot examine {path}: {error:?}"),
    };
    if file_type == DescriptorType::Directory {
        let source = kind == abi::SOURCE_PATH;
        let descriptor = join(
            path,
            if source {
                "module-info.java"
            } else {
                "module-info.class"
            },
        );
        let bytes = match read_bytes(
            runtime,
            &descriptor.encode_utf16().collect::<Vec<_>>(),
            release,
        ) {
            Ok(bytes) => bytes,
            Err(ErrorCode::NoEntry | ErrorCode::NotDirectory | ErrorCode::IsDirectory) => {
                return Ok(None);
            }
            Err(error) => anyhow::bail!("cannot read {descriptor}: {error:?}"),
        };
        if source {
            let text: Vec<_> = std::str::from_utf8(&bytes)?.encode_utf16().collect();
            let tokens = tokenize(&text, version);
            let tree = syntax::parse_compilation_unit(&tokens)
                .map_err(|error| anyhow::anyhow!("invalid descriptor {descriptor}: {error:?}"))?;
            let UnitDeclaration::Modular(module) = tree.declaration else {
                anyhow::bail!("invalid source module descriptor {descriptor}");
            };
            let name = module
                .name
                .into_iter()
                .map(|part| part.text)
                .collect::<Vec<_>>()
                .join(".");
            return Ok(Some(name));
        }
        return ClassPath::module_name(&bytes, version).map(Some);
    }
    if kind == abi::SOURCE_PATH
        || file_type != DescriptorType::RegularFile
        || !path.ends_with(".jar")
    {
        return Ok(None);
    }
    let bytes = read_bytes(runtime, &path.encode_utf16().collect::<Vec<_>>(), release)
        .map_err(|error| anyhow::anyhow!("cannot read {path}: {error:?}"))?;
    let mut jar = BinaryArchive::open_class_path(Cursor::new(bytes), version)?;
    if let Some(index) = jar.units()[0]
        .entries
        .iter()
        .position(|entry| entry.name == "module-info.class")
    {
        return ClassPath::module_name(&jar.read_entry(0, index)?, version).map(Some);
    }
    jar.automatic_name(file_name(path), version)
        .map(Some)
        .map_err(|error| anyhow::anyhow!("{path}: {error:#}"))
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn valid_name(name: &str, release: i32) -> bool {
    NameQuery::Qualified.check(&name.encode_utf16().collect::<Vec<_>>(), release, release)
        == Some(true)
}

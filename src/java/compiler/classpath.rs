//! Class and module names from the compilation task's binary libraries.

use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    io::{Read, Seek},
};

use anyhow::{Context, Result, ensure};

use crate::java::{
    binary_archive::{BinaryArchive, Scope},
    classfile::{
        ANNOTATION, ClassFile, ClassNesting, FINAL, INTERFACE, ModuleDescriptor, RecordComponent,
        RuntimeAnnotation,
    },
    platform::{SystemModules, system_modules},
};

use super::{
    JavaVersion,
    constants::Constant,
    enter::package_prefixes,
    signature::{self, Argument, ClassSignature, MethodSignature, Type},
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct BinaryTypeId(usize);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Location {
    ClassPath,
    ModulePath,
}

fn platform_class_signature(
    name: &str,
    parent: Option<&str>,
    interfaces: &[&str],
) -> Option<ClassSignature> {
    if let Some(signature) = crate::wasm::platform_class_signature(name) {
        return signature::class(signature);
    }
    fn single_type_parameter(name: &str) -> bool {
        matches!(
            name,
            "java/lang/Iterable"
                | "java/lang/Comparable"
                | "java/lang/Enum"
                | "java/lang/Class"
                | "java/util/Optional"
                | "java/util/Comparator"
        ) || matches!(
            name.strip_prefix("java/util/"),
            Some(
                "Iterator"
                    | "Enumeration"
                    | "ListIterator"
                    | "Collection"
                    | "List"
                    | "Set"
                    | "SortedSet"
                    | "NavigableSet"
                    | "SequencedSet"
                    | "SequencedCollection"
                    | "Queue"
                    | "Deque"
                    | "AbstractCollection"
                    | "AbstractList"
                    | "AbstractSet"
                    | "AbstractSequentialList"
                    | "AbstractQueue"
                    | "ArrayList"
                    | "LinkedList"
                    | "ArrayDeque"
                    | "HashSet"
                    | "LinkedHashSet"
                    | "Vector"
                    | "Stack"
            )
        )
    }

    let (parameters, bound): (&[&str], Option<&str>) = match name {
        "java/lang/reflect/Constructor" => (&["T"], None),
        "java/lang/reflect/TypeVariable" => (&["D"], Some("java/lang/reflect/GenericDeclaration")),
        "java/util/Map" | "java/util/Map$Entry" => (&["K", "V"], None),
        _ if single_type_parameter(name) => (&["E"], None),
        _ => (functional_parameters(name), None),
    };
    let self_comparable = matches!(
        name,
        "java/lang/Boolean"
            | "java/lang/Byte"
            | "java/lang/Character"
            | "java/lang/Short"
            | "java/lang/Integer"
            | "java/lang/Long"
            | "java/lang/Float"
            | "java/lang/Double"
            | "java/lang/String"
            | "java/io/File"
            | "java/util/Date"
            | "java/util/Calendar"
    );
    (!parameters.is_empty() || self_comparable).then(|| ClassSignature {
        parameters: parameters
            .iter()
            .map(|name| signature::TypeParameter {
                name: (*name).into(),
                bounds: bound.into_iter().map(Type::class).collect(),
            })
            .collect(),
        parents: parent
            .into_iter()
            .chain(interfaces.iter().copied())
            .map(|parent| Type::Class {
                name: parent.into(),
                arguments: if !parameters.is_empty() && single_type_parameter(parent) {
                    vec![Argument::Exact(Type::Variable("E".into()))]
                } else if matches!(
                    name,
                    "java/util/function/UnaryOperator" | "java/util/function/BinaryOperator"
                ) && matches!(
                    parent,
                    "java/util/function/Function" | "java/util/function/BiFunction"
                ) {
                    functional_parameters(parent)
                        .iter()
                        .map(|_| Argument::Exact(Type::Variable("E".into())))
                        .collect()
                } else if self_comparable && parent == "java/lang/Comparable" {
                    vec![Argument::Exact(Type::class(name))]
                } else {
                    Vec::new()
                },
            })
            .collect(),
    })
}

fn functional_parameters(name: &str) -> &'static [&'static str] {
    if matches!(
        name,
        "java/util/concurrent/Callable" | "java/security/PrivilegedAction"
    ) {
        return &["E"];
    }
    match name.strip_prefix("java/util/function/").unwrap_or_default() {
        "Supplier" | "Consumer" | "Predicate" | "UnaryOperator" | "BinaryOperator"
        | "IntFunction" | "LongFunction" | "DoubleFunction" | "ToIntFunction"
        | "ToLongFunction" | "ToDoubleFunction" | "ObjIntConsumer" | "ObjLongConsumer"
        | "ObjDoubleConsumer" => &["E"],
        "Function" | "BiConsumer" | "BiPredicate" | "ToIntBiFunction" | "ToLongBiFunction"
        | "ToDoubleBiFunction" => &["E", "U"],
        "BiFunction" => &["E", "U", "R"],
        _ => &[],
    }
}

fn functional_signature(name: &str, method: &str, descriptor: &str) -> Option<&'static str> {
    let interface = name.strip_prefix("java/util/function/").unwrap_or(name);
    match (interface, method, descriptor) {
        ("Function", "apply", "(Ljava/lang/Object;)Ljava/lang/Object;") => Some("(TE;)TU;"),
        ("BiFunction", "apply", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;") => {
            Some("(TE;TU;)TR;")
        }
        ("BiConsumer", "accept", "(Ljava/lang/Object;Ljava/lang/Object;)V") => Some("(TE;TU;)V"),
        ("BiPredicate", "test", "(Ljava/lang/Object;Ljava/lang/Object;)Z") => Some("(TE;TU;)Z"),
        ("java/util/concurrent/Callable", "call", "()Ljava/lang/Object;")
        | ("java/security/PrivilegedAction", "run", "()Ljava/lang/Object;") => Some("()TE;"),
        ("IntFunction", "apply", "(I)Ljava/lang/Object;") => Some("(I)TE;"),
        ("LongFunction", "apply", "(J)Ljava/lang/Object;") => Some("(J)TE;"),
        ("DoubleFunction", "apply", "(D)Ljava/lang/Object;") => Some("(D)TE;"),
        ("ToIntFunction", "applyAsInt", "(Ljava/lang/Object;)I") => Some("(TE;)I"),
        ("ToLongFunction", "applyAsLong", "(Ljava/lang/Object;)J") => Some("(TE;)J"),
        ("ToDoubleFunction", "applyAsDouble", "(Ljava/lang/Object;)D") => Some("(TE;)D"),
        ("ToIntBiFunction", "applyAsInt", "(Ljava/lang/Object;Ljava/lang/Object;)I") => {
            Some("(TE;TU;)I")
        }
        ("ToLongBiFunction", "applyAsLong", "(Ljava/lang/Object;Ljava/lang/Object;)J") => {
            Some("(TE;TU;)J")
        }
        ("ToDoubleBiFunction", "applyAsDouble", "(Ljava/lang/Object;Ljava/lang/Object;)D") => {
            Some("(TE;TU;)D")
        }
        ("ObjIntConsumer", "accept", "(Ljava/lang/Object;I)V") => Some("(TE;I)V"),
        ("ObjLongConsumer", "accept", "(Ljava/lang/Object;J)V") => Some("(TE;J)V"),
        ("ObjDoubleConsumer", "accept", "(Ljava/lang/Object;D)V") => Some("(TE;D)V"),
        _ => None,
    }
}

pub(super) struct BinaryType {
    pub name: String,
    pub module: String,
    pub application_fallback: bool,
    pub access: u16,
    pub owner: Option<String>,
    pub super_class: Option<String>,
    pub interfaces: Vec<String>,
    pub fields: Vec<BinaryField>,
    pub methods: Vec<BinaryMethod>,
    pub record: Option<Vec<RecordComponent>>,
    pub permitted_subclasses: Option<Vec<String>>,
    pub signature: Option<ClassSignature>,
    pub annotation: Option<BinaryAnnotation>,
}

pub(super) struct BinaryAnnotation {
    pub meta: Vec<RuntimeAnnotation>,
    pub defaulted_elements: HashSet<String>,
}

pub(super) struct BinaryMethod {
    pub name: String,
    pub descriptor: String,
    pub access: u16,
    pub generic: bool,
    pub signature: Option<MethodSignature>,
    pub exceptions: Vec<String>,
}

pub(super) struct BinaryField {
    pub name: String,
    pub descriptor: String,
    pub access: u16,
    pub signature: Option<Type>,
    pub constant: Option<Constant>,
}

#[derive(Default)]
struct Namespace {
    packages: HashSet<String>,
    top_level: HashMap<String, BinaryTypeId>,
    members: HashMap<String, HashMap<String, BinaryTypeId>>,
    binary: HashMap<String, BinaryTypeId>,
}

#[derive(Default)]
pub struct ClassPath {
    pub(super) modules: HashMap<String, ModuleDescriptor>,
    pub(super) module_roots: Option<Vec<String>>,
    pub(super) platform: Option<&'static SystemModules>,
    namespaces: HashMap<String, Namespace>,
    application_fallback: Namespace,
    types: Vec<BinaryType>,
}

impl ClassPath {
    /// Create a class path with the selected Rust runtime's Java declarations.
    pub fn with_platform(target: JavaVersion) -> Self {
        let release = target.release();
        let mut class_path = Self {
            platform: system_modules(release),
            ..Self::default()
        };
        for class in crate::wasm::platform_classes(release) {
            let signature = platform_class_signature(class.name, class.parent, &class.interfaces);
            let annotation = (class.access & ANNOTATION != 0).then(|| BinaryAnnotation {
                meta: class.annotations,
                defaulted_elements: class.annotation_defaults.into_keys().collect(),
            });
            let (package, binary) = class.name.rsplit_once('/').unwrap_or(("", class.name));
            let (name, owner) = match binary.rsplit_once('$') {
                Some((owner, name)) => (
                    (!name.starts_with(|ch: char| ch.is_ascii_digit())).then(|| name.to_owned()),
                    Some(format!("{}.{}", package.replace('/', "."), owner)),
                ),
                None => (Some(binary.into()), None),
            };
            class_path.register(
                name,
                BinaryType {
                    name: class.name.replace('/', "."),
                    module: class.module.into(),
                    application_fallback: class.application,
                    access: class.access,
                    owner,
                    super_class: class.parent.map(|name| name.replace('/', ".")),
                    interfaces: class
                        .interfaces
                        .into_iter()
                        .map(|name| name.replace('/', "."))
                        .collect(),
                    fields: class
                        .fields
                        .into_iter()
                        .map(|field| {
                            let reference = field.reference;
                            let constant = field.constant.and_then(|literal| {
                                Constant::from_classfile(literal, &reference.descriptor)
                            });
                            BinaryField {
                                access: field.access,
                                name: reference.name,
                                descriptor: reference.descriptor,
                                signature: None,
                                constant,
                            }
                        })
                        .collect(),
                    methods: class
                        .methods
                        .into_iter()
                        .map(|(access, method)| {
                            let signature = match (
                                class.name,
                                method.name.as_str(),
                                method.descriptor.as_str(),
                            ) {
                                ("java/lang/Comparable", "compareTo", "(Ljava/lang/Object;)I") => {
                                    Some("(TE;)I")
                                }
                                ("java/lang/Iterable", "iterator", "()Ljava/util/Iterator;") => {
                                    Some("()Ljava/util/Iterator<TE;>;")
                                }
                                ("java/util/Iterator", "next", "()Ljava/lang/Object;") => {
                                    Some("()TE;")
                                }
                                (
                                    "java/util/Enumeration",
                                    "nextElement",
                                    "()Ljava/lang/Object;",
                                ) => Some("()TE;"),
                                (
                                    "java/util/Enumeration",
                                    "asIterator",
                                    "()Ljava/util/Iterator;",
                                ) => Some("()Ljava/util/Iterator<TE;>;"),
                                (
                                    "java/util/Map",
                                    "get" | "remove",
                                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                                ) => Some("(Ljava/lang/Object;)TV;"),
                                (
                                    "java/util/Map",
                                    "put",
                                    "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                                ) => Some("(TK;TV;)TV;"),
                                ("java/util/Map", "keySet", "()Ljava/util/Set;") => {
                                    Some("()Ljava/util/Set<TK;>;")
                                }
                                ("java/util/Map", "values", "()Ljava/util/Collection;") => {
                                    Some("()Ljava/util/Collection<TV;>;")
                                }
                                ("java/util/Map", "entrySet", "()Ljava/util/Set;") => {
                                    Some("()Ljava/util/Set<Ljava/util/Map$Entry<TK;TV;>;>;")
                                }
                                ("java/util/Map$Entry", "getKey", "()Ljava/lang/Object;") => {
                                    Some("()TK;")
                                }
                                ("java/util/Map$Entry", "getValue", "()Ljava/lang/Object;") => {
                                    Some("()TV;")
                                }
                                (
                                    "java/util/Map$Entry",
                                    "setValue",
                                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                                ) => Some("(TV;)TV;"),
                                ("java/util/List", "get", "(I)Ljava/lang/Object;") => {
                                    Some("(I)TE;")
                                }
                                (
                                    "java/util/Comparator",
                                    "compare",
                                    "(Ljava/lang/Object;Ljava/lang/Object;)I",
                                ) => Some("(TE;TE;)I"),
                                ("java/util/function/Supplier", "get", "()Ljava/lang/Object;") => {
                                    Some("()TE;")
                                }
                                (
                                    "java/util/function/Consumer",
                                    "accept",
                                    "(Ljava/lang/Object;)V",
                                ) => Some("(TE;)V"),
                                (
                                    "java/util/function/Predicate",
                                    "test",
                                    "(Ljava/lang/Object;)Z",
                                ) => Some("(TE;)Z"),
                                (
                                    "java/util/Collections",
                                    "singletonList",
                                    "(Ljava/lang/Object;)Ljava/util/List;",
                                )
                                | (
                                    "java/util/List",
                                    "of",
                                    "(Ljava/lang/Object;)Ljava/util/List;",
                                ) => Some("<E:Ljava/lang/Object;>(TE;)Ljava/util/List<TE;>;"),
                                ("java/util/Collections", "emptyList", "()Ljava/util/List;")
                                | ("java/util/List", "of", "()Ljava/util/List;") => {
                                    Some("<E:Ljava/lang/Object;>()Ljava/util/List<TE;>;")
                                }
                                (
                                    "java/util/Arrays",
                                    "asList",
                                    "([Ljava/lang/Object;)Ljava/util/List;",
                                ) => Some("<E:Ljava/lang/Object;>([TE;)Ljava/util/List<TE;>;"),
                                (
                                    "java/util/List",
                                    "of",
                                    "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/List;",
                                ) => Some("<E:Ljava/lang/Object;>(TE;TE;)Ljava/util/List<TE;>;"),
                                (
                                    "java/util/Collections",
                                    "singleton",
                                    "(Ljava/lang/Object;)Ljava/util/Set;",
                                ) => Some("<E:Ljava/lang/Object;>(TE;)Ljava/util/Set<TE;>;"),
                                ("java/util/Collections", "emptySet", "()Ljava/util/Set;") => {
                                    Some("<E:Ljava/lang/Object;>()Ljava/util/Set<TE;>;")
                                }
                                ("java/util/Optional", "empty", "()Ljava/util/Optional;") => {
                                    Some("<E:Ljava/lang/Object;>()Ljava/util/Optional<TE;>;")
                                }
                                (
                                    "java/util/Optional",
                                    "of" | "ofNullable",
                                    "(Ljava/lang/Object;)Ljava/util/Optional;",
                                ) => Some("<E:Ljava/lang/Object;>(TE;)Ljava/util/Optional<TE;>;"),
                                ("java/util/Optional", "get", "()Ljava/lang/Object;") => {
                                    Some("()TE;")
                                }
                                (
                                    "java/util/Optional",
                                    "orElse",
                                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                                ) => Some("(TE;)TE;"),
                                _ => functional_signature(
                                    class.name,
                                    &method.name,
                                    &method.descriptor,
                                ),
                            }
                            .or_else(|| {
                                crate::wasm::platform_method_signature(
                                    class.name,
                                    &method.name,
                                    &method.descriptor,
                                )
                            })
                            .and_then(signature::method);
                            BinaryMethod {
                                exceptions: crate::wasm::platform_method_exceptions(
                                    class.name,
                                    &method.name,
                                    &method.descriptor,
                                    release,
                                )
                                .iter()
                                .map(|name| (*name).to_owned())
                                .collect(),
                                access,
                                name: method.name,
                                descriptor: method.descriptor,
                                generic: signature
                                    .as_ref()
                                    .is_some_and(|value| !value.parameters.is_empty()),
                                signature,
                            }
                        })
                        .collect(),
                    record: None,
                    permitted_subclasses: None,
                    signature,
                    annotation,
                },
            );
        }
        class_path
    }

    pub(super) fn has_module(&self, name: &str) -> bool {
        self.modules.contains_key(name)
            || self
                .platform
                .is_some_and(|system| system.descriptors.contains_key(name))
    }

    pub(super) fn depends_on(&self, root: &str, required: &str) -> bool {
        let mut pending = vec![root];
        let mut seen = HashSet::new();
        while let Some(module) = pending.pop() {
            if module == required {
                return true;
            }
            if let Some(descriptor) = self.modules.get(module).filter(|_| seen.insert(module)) {
                pending.extend(descriptor.requires.iter().map(|(name, _)| name.as_str()));
            }
        }
        false
    }

    /// Select the explicitly resolved module roots for an unnamed compilation.
    pub fn set_module_roots(&mut self, requested: &[&str], release: JavaVersion) -> Result<()> {
        let mut roots = Vec::new();
        for &name in requested {
            if name == "ALL-MODULE-PATH" {
                roots.extend(self.modules.keys().cloned());
            } else {
                ensure!(
                    self.has_module(name)
                        || crate::java::platform::has_module(release.release(), name),
                    "module not found: {name}"
                );
                roots.push(name.to_owned());
            }
        }
        roots.sort();
        roots.dedup();
        self.module_roots = Some(roots);
        Ok(())
    }
    /// Read the declared name of a compiled module descriptor.
    pub fn module_name(bytes: &[u8], release: JavaVersion) -> Result<String> {
        Ok(Self::read_module(bytes, release, false)?.name)
    }

    fn read_module(bytes: &[u8], target: JavaVersion, preview: bool) -> Result<ModuleDescriptor> {
        ClassFile::read(bytes, target, preview)?
            .module
            .context("module-info.class has no module descriptor")
    }

    /// Add a library selected for the given Java release. Class-path entries
    /// are searched in insertion order. A module-path library has a descriptor.
    pub fn add_archive<R: Read + Seek>(
        &mut self,
        mut archive: BinaryArchive<R>,
        location: Location,
        target: JavaVersion,
        preview: bool,
    ) -> Result<()> {
        let descriptor = if location == Location::ModulePath {
            let entry = archive.units()[0]
                .entries
                .iter()
                .position(|entry| entry.name == "module-info.class")
                .context("module-path archive has no module-info.class")?;
            let descriptor = Self::read_module(&archive.read_entry(0, entry)?, target, preview)?;
            ensure!(
                !self.modules.contains_key(&descriptor.name),
                "duplicate module {}",
                descriptor.name
            );
            Some(descriptor)
        } else {
            None
        };
        self.add_archive_classes(archive, descriptor, target, preview)
    }

    /// Load an ordinary JAR on the module path. The discovered automatic name
    /// applies when the selected archive view has no module descriptor.
    pub fn add_module_archive<R: Read + Seek>(
        &mut self,
        mut archive: BinaryArchive<R>,
        automatic_name: &str,
        target: JavaVersion,
    ) -> Result<()> {
        if archive.units()[0]
            .entries
            .iter()
            .any(|entry| entry.name == "module-info.class")
        {
            return self.add_archive(archive, Location::ModulePath, target, false);
        }
        let descriptor = archive.read_automatic_module(automatic_name.to_owned(), target, false)?;
        self.add_archive_classes(archive, Some(descriptor), target, false)
    }

    fn add_archive_classes<R: Read + Seek>(
        &mut self,
        mut archive: BinaryArchive<R>,
        descriptor: Option<ModuleDescriptor>,
        target: JavaVersion,
        preview: bool,
    ) -> Result<()> {
        let module = descriptor
            .as_ref()
            .map_or("", |descriptor| descriptor.name.as_str());
        ensure!(
            module.is_empty() || !self.has_module(module),
            "duplicate module {module}"
        );
        let mut pending = Vec::new();
        for unit in 0..archive.units().len() {
            if !matches!(
                archive.units()[unit].scope,
                Scope::Application | Scope::Dependency | Scope::Provided
            ) {
                continue;
            }
            for entry in 0..archive.units()[unit].entries.len() {
                let path = &archive.units()[unit].entries[entry].name;
                let Some(class) = path
                    .strip_suffix(".class")
                    .filter(|name| *name != "module-info" && !name.starts_with("META-INF/"))
                else {
                    continue;
                };
                let class = class.to_owned();
                pending.push(Self::read_class(
                    &class,
                    &archive.read_entry(unit, entry)?,
                    module,
                    target,
                    preview,
                )?);
            }
        }
        for (name, ty) in pending {
            self.register(name, ty);
        }
        if let Some(descriptor) = descriptor {
            self.modules.insert(descriptor.name.clone(), descriptor);
        }
        Ok(())
    }

    /// Add classfiles indexed by their paths relative to a class-path directory.
    pub fn add_class_directory(
        &mut self,
        files: &[(String, Vec<u8>)],
        target: JavaVersion,
        preview: bool,
    ) -> Result<()> {
        self.add_directory(files, "", target, preview)
    }

    /// Load the descriptor and classes of an exploded module.
    pub fn add_module_directory(
        &mut self,
        descriptor: &[u8],
        files: &[(String, Vec<u8>)],
        target: JavaVersion,
    ) -> Result<()> {
        let descriptor = Self::read_module(descriptor, target, false)?;
        ensure!(
            !self.has_module(&descriptor.name),
            "duplicate module {}",
            descriptor.name
        );
        self.add_directory(files, &descriptor.name, target, false)?;
        self.modules.insert(descriptor.name.clone(), descriptor);
        Ok(())
    }

    fn add_directory(
        &mut self,
        files: &[(String, Vec<u8>)],
        module: &str,
        target: JavaVersion,
        preview: bool,
    ) -> Result<()> {
        let pending = files
            .iter()
            .filter_map(|(path, bytes)| {
                let class = path
                    .strip_suffix(".class")
                    .filter(|&name| name != "module-info")?;
                Some(Self::read_class(class, bytes, module, target, preview))
            })
            .collect::<Result<Vec<_>>>()?;
        for (name, ty) in pending {
            self.register(name, ty);
        }
        Ok(())
    }

    fn read_class(
        name: &str,
        bytes: &[u8],
        module: &str,
        target: JavaVersion,
        preview: bool,
    ) -> Result<(Option<String>, BinaryType)> {
        let file = ClassFile::read(bytes, target, preview)
            .with_context(|| format!("reading class-path type {name}"))?;
        ensure!(file.name == name, "{name}.class declares {}", file.name);
        Self::summarize(file, module)
    }

    /// The dotted JVM binary name of a type returned by name resolution.
    pub fn binary_name(&self, id: BinaryTypeId) -> &str {
        &self.ty(id).name
    }

    pub(super) fn ty(&self, id: BinaryTypeId) -> &BinaryType {
        &self.types[id.0]
    }

    pub(super) fn binary_type(&self, module: &str, name: &str) -> Option<BinaryTypeId> {
        self.lookup_type(module, |namespace| namespace.binary.get(name).copied())
    }

    pub(super) fn top_level(&self, module: &str, canonical: &str) -> Option<BinaryTypeId> {
        self.lookup_type(module, |namespace| {
            namespace.top_level.get(canonical).copied()
        })
    }

    fn lookup_type(
        &self,
        module: &str,
        lookup: impl Fn(&Namespace) -> Option<BinaryTypeId>,
    ) -> Option<BinaryTypeId> {
        self.namespaces.get(module).and_then(&lookup).or_else(|| {
            if module.is_empty() {
                lookup(&self.application_fallback)
            } else {
                None
            }
        })
    }

    pub(super) fn member(&self, owner: BinaryTypeId, name: &str) -> Option<BinaryTypeId> {
        let ty = self.ty(owner);
        let namespace = if ty.application_fallback {
            &self.application_fallback
        } else {
            self.namespaces.get(&ty.module)?
        };
        namespace.members.get(&ty.name)?.get(name).copied()
    }

    pub(super) fn has_package(&self, module: &str, name: &str) -> bool {
        self.namespaces
            .get(module)
            .is_some_and(|namespace| namespace.packages.contains(name))
            || (module.is_empty() && self.application_fallback.packages.contains(name))
    }

    fn summarize(file: ClassFile, module: &str) -> Result<(Option<String>, BinaryType)> {
        let annotation = if file.access & ANNOTATION != 0 {
            let mut defaulted_elements = HashSet::new();
            for method in &file.methods {
                if file.annotation_default(method)?.is_some() {
                    defaulted_elements.insert(method.name.clone());
                }
            }
            Some(BinaryAnnotation {
                meta: file.runtime_annotations(|_| true)?,
                defaulted_elements,
            })
        } else {
            None
        };
        let fields = file
            .fields
            .iter()
            .map(|field| BinaryField {
                name: field.name.clone(),
                descriptor: field.descriptor.clone(),
                access: field.access,
                signature: field.signature.as_deref().and_then(signature::field),
                constant: field
                    .constant
                    .filter(|_| field.access & FINAL != 0)
                    .and_then(|index| {
                        Constant::from_classfile(file.literal(index).ok()?, &field.descriptor)
                    }),
            })
            .collect();
        let (name, owner, access) = match file.nesting {
            ClassNesting::TopLevel => (Some(file.simple_name), None, file.access),
            ClassNesting::Member { owner, access }
                if file
                    .name
                    .strip_prefix(&owner)
                    .and_then(|name| name.strip_prefix('$'))
                    == Some(file.simple_name.as_str()) =>
            {
                (
                    Some(file.simple_name),
                    Some(owner.replace('/', ".")),
                    access,
                )
            }
            ClassNesting::Member { .. } => (None, None, file.access),
            ClassNesting::LocalOrAnonymous => (None, None, file.access),
        };
        Ok((
            name,
            BinaryType {
                name: file.name.replace('/', "."),
                module: module.into(),
                application_fallback: false,
                access,
                annotation,
                owner,
                record: file.record,
                permitted_subclasses: file.permitted_subclasses.map(|names| {
                    names
                        .into_iter()
                        .map(|name| name.replace('/', "."))
                        .collect()
                }),
                signature: file.signature.as_deref().and_then(signature::class),
                super_class: file
                    .super_class
                    .filter(|_| file.access & INTERFACE == 0)
                    .map(|name| name.replace('/', ".")),
                interfaces: file
                    .interfaces
                    .into_iter()
                    .map(|name| name.replace('/', "."))
                    .collect(),
                fields,
                methods: file
                    .methods
                    .into_iter()
                    .map(|method| BinaryMethod {
                        exceptions: method.exceptions,
                        name: method.name,
                        descriptor: method.descriptor,
                        access: method.access,
                        generic: method
                            .signature
                            .as_deref()
                            .is_some_and(|sig| sig.starts_with('<')),
                        signature: method.signature.as_deref().and_then(signature::method),
                    })
                    .collect(),
            },
        ))
    }

    fn register(&mut self, name: Option<String>, ty: BinaryType) {
        let namespace = if ty.application_fallback {
            &mut self.application_fallback
        } else {
            self.namespaces.entry(ty.module.clone()).or_default()
        };
        let Entry::Vacant(entry) = namespace.binary.entry(ty.name.clone()) else {
            return;
        };
        let id = BinaryTypeId(self.types.len());
        entry.insert(id);
        let package = ty.name.rsplit_once('.').map_or("", |(package, _)| package);
        namespace
            .packages
            .extend(package_prefixes(package).map(str::to_owned));
        if let Some(name) = name {
            if let Some(owner) = &ty.owner {
                namespace
                    .members
                    .entry(owner.clone())
                    .or_default()
                    .entry(name)
                    .or_insert(id);
            } else if name != "package-info" {
                namespace.top_level.insert(ty.name.clone(), id);
            }
        }
        self.types.push(ty);
    }
}

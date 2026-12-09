//! Classpath lookup and the WasmGC layout of loaded classes.

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    io::{Read, Seek},
    rc::Rc,
};

use anyhow::{Context, Result, ensure};
use wasm_encoder::{
    ArrayType, BlockType, CompositeInnerType, CompositeType, FieldType, HeapType, Instruction as W,
    RefType, StorageType, StructType, SubType, TypeSection, ValType,
};

use crate::java::{
    JavaVersion,
    binary_archive::{BinaryArchive, Kind, ResourceEntry, ResourceNames, Scope},
    classfile::{
        ABSTRACT, ClassFile, ClassNesting, FINAL, INTERFACE, ModuleDescriptor, PRIVATE, PROTECTED,
        PUBLIC, RuntimeAnnotation, STATIC,
    },
    platform::system_modules,
};

use super::{
    Body, Value,
    arrays::Component,
    exceptions::{Builtin, BuiltinMethod, LinkageFailure, PAYLOAD, THROWABLE_FIELDS},
};

pub(super) const OBJECT: u32 = 0;
const OBJECT_NAME: &str = "java/lang/Object";

struct Layout {
    file: Option<Rc<ClassFile>>,
    builtin: Option<Builtin>,
    hidden: Option<(u32, String)>,
    parent: Option<u32>,
    interfaces: Vec<u32>,
    superinterfaces: BTreeSet<u32>,
    fields: Vec<FieldType>,
    array: Option<(String, Component)>,
}

pub(super) struct Classes<R> {
    archive: BinaryArchive<R>,
    module_names: Vec<String>,
    origins: HashMap<String, usize>,
    split_packages: HashSet<String>,
    target: JavaVersion,
    preview: bool,
    remap_servlet: bool,
    indices: HashMap<String, u32>,
    layouts: Vec<Layout>,
    reference_array: Option<u32>,
    dynamic_array: Option<u32>,
}

impl<R: Read + Seek> Classes<R> {
    pub fn new(archive: BinaryArchive<R>, target: JavaVersion, preview: bool) -> Self {
        let mut module_names: Vec<_> = system_modules(target.release())
            .into_iter()
            .flat_map(|system| system.descriptors.keys().copied())
            .chain(
                archive
                    .named_modules()
                    .values()
                    .map(|module| module.name.as_str()),
            )
            .map(str::to_owned)
            .collect();
        module_names.sort_unstable();
        let mut split_packages = HashSet::new();
        if archive.units().len() > 1 {
            let mut packages = HashMap::new();
            for (index, unit) in archive.units().iter().enumerate() {
                if !matches!(
                    unit.scope,
                    Scope::Application | Scope::Dependency | Scope::Provided
                ) || archive.named_modules().contains_key(&index)
                {
                    continue;
                }
                for entry in unit.entries.iter().filter(|entry| entry.is_class()) {
                    if let Some((name, _)) = entry.name.rsplit_once('/')
                        && *packages.entry(name).or_insert(index) != index
                    {
                        split_packages.insert(name.to_owned());
                    }
                }
            }
        }
        Self {
            archive,
            module_names,
            origins: HashMap::new(),
            split_packages,
            target,
            preview,
            remap_servlet: false,
            indices: HashMap::from([(OBJECT_NAME.to_owned(), OBJECT)]),
            layouts: vec![Layout {
                file: None,
                builtin: Some(Builtin::Object),
                hidden: None,
                parent: None,
                interfaces: Vec::new(),
                superinterfaces: BTreeSet::new(),
                fields: Vec::new(),
                array: None,
            }],
            reference_array: None,
            dynamic_array: None,
        }
    }

    pub fn separate_application_loader(&self) -> bool {
        matches!(
            self.archive.kind(),
            Kind::SpringBootJar | Kind::SpringBootWar
        )
    }

    pub fn target_release(&self) -> u16 {
        self.target.release()
    }

    pub fn preview_enabled(&self) -> bool {
        self.preview
    }

    pub fn archive_unit(&self, class: u32) -> Option<usize> {
        self.origins.get(self.name(class)).copied()
    }

    pub fn package_attribute(&self, unit: usize, section: &str, name: &str) -> Option<&str> {
        self.archive.units()[unit]
            .manifest
            .package_attribute(section, name)
    }

    pub fn archive_location(&self, unit: usize) -> String {
        crate::wasm::archive_runtime::web::deployment_address(Some(
            &self.archive.units()[unit].path,
        ))
    }

    pub fn split_package(&self, name: &str) -> bool {
        self.split_packages.contains(name)
    }

    pub fn archive_module(&self, class: u32) -> Option<usize> {
        self.archive_module_of(self.name(class))
    }

    fn archive_module_of(&self, name: &str) -> Option<usize> {
        let unit = *self.origins.get(name)?;
        self.archive
            .named_modules()
            .contains_key(&unit)
            .then_some(unit)
    }

    pub fn archive_modules(&self) -> &std::collections::BTreeMap<usize, ModuleDescriptor> {
        self.archive.named_modules()
    }

    pub fn archive_annotations(
        &mut self,
        unit: usize,
        class: &str,
    ) -> Result<Option<Vec<RuntimeAnnotation>>> {
        let name = format!("{class}.class");
        let Ok(entry) = self.archive.units()[unit]
            .entries
            .binary_search_by(|entry| entry.name.cmp(&name))
        else {
            return Ok(None);
        };
        let bytes = self.archive.read_entry(unit, entry)?;
        let file = ClassFile::read_with_servlet_namespace(
            &bytes,
            self.target,
            self.preview,
            self.remap_servlet,
        )?;
        ensure!(file.name == class, "{name} declares class {}", file.name);
        Ok(Some(file.runtime_annotations(|_| true)?))
    }

    pub fn classpath_annotations(&mut self, class: &str) -> Result<Vec<RuntimeAnnotation>> {
        for unit in 0..self.archive.units().len() {
            let scope = self.archive.units()[unit].scope;
            if matches!(
                scope,
                Scope::Application | Scope::Dependency | Scope::Provided
            ) && !self.archive.named_modules().contains_key(&unit)
                && let Some(annotations) = self.archive_annotations(unit, class)?
            {
                return Ok(annotations);
            }
        }
        Ok(Vec::new())
    }

    pub fn module_id(&self, name: &str) -> i32 {
        1 + self
            .module_names
            .binary_search_by(|key| key.as_str().cmp(name))
            .expect("known module name") as i32
    }

    pub fn boot_module_names(&self) -> impl Iterator<Item = &str> {
        self.module_names.iter().map(String::as_str).filter(|name| {
            if let Some(system) = system_modules(self.target.release())
                .filter(|system| system.descriptors.contains_key(name))
            {
                self.archive.system_module_resolved(name, system)
            } else {
                true
            }
        })
    }

    pub fn module_descriptor(&self, name: &str) -> Option<&ModuleDescriptor> {
        system_modules(self.target.release())
            .and_then(|system| system.descriptors.get(name))
            .or_else(|| {
                self.archive_modules()
                    .values()
                    .find(|module| module.name == name)
            })
    }

    pub fn resolved_module_location(&self, name: &str) -> String {
        if let Some((&unit, _)) = self
            .archive_modules()
            .iter()
            .find(|(_, module)| module.name == name)
        {
            self.archive_location(unit)
        } else {
            format!("jrt:/{name}")
        }
    }

    pub fn module_can_read(&self, from: &str, to: Option<&str>) -> bool {
        if to.is_none()
            && self
                .module_descriptor(from)
                .is_some_and(|module| module.automatic)
        {
            return true;
        }
        let system = system_modules(self.target.release()).expect("module query target");
        self.archive.reads_named_module(system, from, to)
    }

    pub fn resolved_reads(&self, from: &str) -> impl Iterator<Item = &str> {
        let system = system_modules(self.target.release()).expect("module query target");
        self.archive
            .readability_graph(system)
            .get(from)
            .into_iter()
            .flatten()
            .map(String::as_str)
            .filter(move |name| *name != from)
    }

    pub fn module_package_access(
        &self,
        from: &str,
        package: &str,
        to: Option<&str>,
        open: bool,
    ) -> bool {
        let Some(descriptor) = self.module_descriptor(from) else {
            return false;
        };
        if !descriptor.packages.contains(package) {
            return false;
        }
        if to == Some(from)
            || self
                .archive
                .module_options()
                .package_access(from, package, to, open)
        {
            return true;
        }
        if let Some(system) = system_modules(self.target.release())
            .filter(|system| system.descriptors.contains_key(from))
        {
            if open {
                system.opens_at_runtime(from, package, to)
            } else {
                system.exports_at_runtime(from, package, to)
            }
        } else if open {
            descriptor.opens_at_runtime(package, to.unwrap_or_default())
        } else {
            descriptor.exports_at_runtime(package, to.unwrap_or_default())
        }
    }

    fn system_module(&self, class: u32) -> Option<super::platform::NamedModule> {
        self.builtin(class)?;
        super::platform::module_of(self.target.release(), package(self.name(class)))
    }

    fn module_name(&self, class: u32) -> Option<&str> {
        self.archive_module(class)
            .map(|unit| self.archive_modules()[&unit].name.as_str())
            .or_else(|| self.system_module(class).map(|module| module.name))
    }

    pub fn system_type_available(&self, class: u32) -> bool {
        self.system_module(class).is_none_or(|module| {
            let system = system_modules(self.target.release())
                .expect("system module data for selected release");
            self.archive.system_module_resolved(module.name, system)
        })
    }

    pub fn reads_type_module(&self, from: usize, target: u32) -> bool {
        self.module_name(target)
            .is_none_or(|module| self.archive.module_reads(from, module))
    }

    pub fn check_type_access(
        &self,
        from: &str,
        target: u32,
        require_readability: bool,
    ) -> Result<()> {
        let target_name = self.name(target);
        let from_unit = self.origins.get(from).copied();
        if from_unit.is_some() && !self.system_type_available(target) {
            return Err(LinkageFailure::missing_class(target_name).into());
        }
        if self.access(target) & PUBLIC == 0 {
            ensure!(
                package(from) == package(target_name),
                LinkageFailure::new(
                    Builtin::IllegalAccessError,
                    format_args!("{from} cannot access class {target_name}"),
                )
            );
            return Ok(());
        }
        // Intrinsics also link Java implementation classes. Their calls use
        // runtime owners instead of a class from the application archive.
        let Some(from_unit) = from_unit else {
            return Ok(());
        };
        let from_module = self
            .archive_modules()
            .get(&from_unit)
            .map(|module| module.name.as_str());
        let Some(target_module) = self.module_name(target) else {
            return Ok(());
        };
        if from_module == Some(target_module) {
            return Ok(());
        }
        let lacks_readability = require_readability
            && from_module.is_some()
            && !self.archive.module_reads(from_unit, target_module);
        let package = package(target_name).replace('/', ".");
        if !lacks_readability
            && self.module_package_access(target_module, &package, from_module, false)
        {
            return Ok(());
        }
        let from_module_label =
            from_module.map_or_else(|| "unnamed module".into(), |name| format!("module {name}"));
        let reason = if lacks_readability {
            format!("{from_module_label} does not read module {target_module}")
        } else {
            format!("module {target_module} does not export {package} to {from_module_label}")
        };
        let from = from.replace('/', ".");
        let target_name = target_name.replace('/', ".");
        Err(LinkageFailure::with_message(Builtin::IllegalAccessError, format_args!(
            "class {from} (in {from_module_label}) cannot access class {target_name} (in module {target_module}) because {reason}"
        )).into())
    }

    pub fn can_override_member_access(&self, caller: u32, owner: u32, flags: u16) -> bool {
        let caller = self.defining_class(caller);
        let caller_module = self.module_name(caller);
        let Some(module) = self.module_name(owner) else {
            return true;
        };
        if caller_module == Some("java.base") || caller_module == Some(module) {
            return true;
        }
        let package = package(self.name(owner)).replace('/', ".");
        if self.module_package_access(module, &package, caller_module, true) {
            return true;
        }
        self.access(owner) & PUBLIC != 0
            && self.module_package_access(module, &package, caller_module, false)
            && (flags & PUBLIC != 0
                || flags & (PROTECTED | STATIC) == (PROTECTED | STATIC)
                    && self.is_subclass(caller, owner))
    }

    pub fn can_access_service(&self, caller: u32, service: u32) -> bool {
        let Some(service) = self.array_element_class(service) else {
            return true;
        };
        if caller == service {
            return true;
        }
        let caller_name = self.name(caller);
        let service_name = self.name(service);
        if self.check_type_access(caller_name, service, false).is_err() {
            return false;
        }
        let same_package = package(caller_name) == package(service_name)
            && self.module_name(caller) == self.module_name(service);
        if self.access(service) & PUBLIC == 0 && !same_package {
            return false;
        }
        let modifiers = self
            .file(service)
            .and_then(|file| match file.nesting {
                ClassNesting::Member { access, .. } => Some(access),
                _ => None,
            })
            .unwrap_or_else(|| self.access(service));
        if modifiers & PRIVATE != 0 {
            return self.loaded_nest_host(caller) == self.loaded_nest_host(service);
        }
        modifiers & PUBLIC != 0
            || same_package
            || modifiers & PROTECTED != 0 && self.is_subclass(caller, service)
    }

    pub fn resource_in_named_module(&self, entry: ResourceEntry) -> bool {
        self.archive.resource_in_named_module(entry)
    }

    pub fn loaded(&self, name: &str) -> Option<u32> {
        self.indices.get(name).copied()
    }

    pub fn remap_servlet_namespace(&mut self, remap: bool) {
        self.remap_servlet = remap;
    }

    pub fn servlet_namespace_remapped(&self) -> bool {
        self.remap_servlet
    }

    pub fn classpath_class_names(&self) -> Vec<String> {
        self.archive.classpath_class_names()
    }

    pub fn bundle_class_names(&mut self) -> Vec<String> {
        let mut children = HashMap::<String, Vec<String>>::new();
        for name in self.classpath_class_names() {
            if let Ok(file) = self.read(&name)
                && let Some(parent) = file.super_class
            {
                children.entry(parent).or_default().push(name);
            }
        }
        let mut pending = vec![
            "java/util/ResourceBundle".into(),
            "java/util/ListResourceBundle".into(),
            "java/util/PropertyResourceBundle".into(),
        ];
        let mut candidates = Vec::new();
        while let Some(parent) = pending.pop() {
            if let Some(names) = children.remove(&parent) {
                pending.extend(names.iter().cloned());
                candidates.extend(names);
            }
        }
        candidates.sort_unstable();
        candidates
    }

    pub fn load_runtime_classes(&mut self) {
        for builtin in Builtin::all() {
            if builtin.since() <= self.target.release()
                && !builtin.name().starts_with("javawc/internal/")
            {
                self.load_builtin(builtin);
            }
        }
    }

    pub fn resource_names(&self) -> std::collections::BTreeMap<Vec<u16>, ResourceNames> {
        self.archive.resource_names()
    }

    pub fn resource_module(&self, entry: ResourceEntry) -> Option<&ModuleDescriptor> {
        self.archive.resource_module(entry)
    }

    pub fn class_module_id(&self, class: u32) -> i32 {
        self.module_name(self.defining_class(class))
            .map_or(0, |name| self.module_id(name))
    }

    pub fn read_resource(
        &mut self,
        entry: ResourceEntry,
    ) -> Result<(Vec<u8>, bool, String, Option<&str>)> {
        self.archive.read_resource(entry)
    }

    pub fn load(&mut self, class: &str) -> Result<u32> {
        if let Some(&id) = self.indices.get(class) {
            return Ok(id);
        }
        if class.starts_with('[') {
            return self.load_array(class);
        }
        enum Load {
            Visit(String),
            Define(ClassFile),
        }
        let mut pending = vec![Load::Visit(class.to_owned())];
        let mut visiting = HashSet::new();
        while let Some(step) = pending.pop() {
            match step {
                Load::Visit(name) => {
                    if self.indices.contains_key(&name) {
                        continue;
                    }
                    if let Some(builtin) = Builtin::by_name(&name) {
                        let since = builtin.since();
                        ensure!(
                            since <= self.target.release(),
                            "class {name} requires Java {since} or later"
                        );
                        self.load_builtin(builtin);
                        continue;
                    }
                    ensure!(
                        !name.starts_with('[') && visiting.insert(name.clone()),
                        "invalid or cyclic class hierarchy at {name}"
                    );
                    let file = self.read(&name)?;
                    let parent = file.super_class.clone().context("missing superclass")?;
                    ensure!(
                        file.access & INTERFACE == 0 || parent == OBJECT_NAME,
                        "interface {name} must specify Object as its superclass"
                    );
                    let interfaces = file.interfaces.clone();
                    pending.push(Load::Define(file));
                    pending.extend(interfaces.into_iter().rev().map(Load::Visit));
                    pending.push(Load::Visit(parent));
                }
                Load::Define(file) => {
                    visiting.remove(&file.name);
                    self.define(file)?;
                }
            }
        }
        Ok(self.indices[class])
    }

    fn define(&mut self, file: ClassFile) -> Result<()> {
        let parent = self.indices[file.super_class.as_deref().context("missing superclass")?];
        ensure!(
            self.access(parent) & (FINAL | INTERFACE) == 0,
            "{} has invalid superclass {}",
            file.name,
            self.name(parent)
        );
        let interfaces: Vec<_> = file
            .interfaces
            .iter()
            .map(|name| self.indices[name])
            .collect();
        let mut unique = HashSet::new();
        for &interface in &interfaces {
            ensure!(
                self.is_interface(interface) && unique.insert(interface),
                "{} has invalid or duplicate superinterface {}",
                file.name,
                self.name(interface)
            );
        }
        for dependency in std::iter::once(parent).chain(interfaces.iter().copied()) {
            self.check_type_access(&file.name, dependency, true)?;
            if let Some(file_of_parent) = self.file(dependency)
                && let Some(permitted) = &file_of_parent.permitted_subclasses
                && (!permitted.contains(&file.name)
                    || self.archive_module_of(&file.name) != self.archive_module(dependency)
                    || file.access & PUBLIC == 0
                        && package(&file.name) != package(self.name(dependency)))
            {
                return Err(LinkageFailure::new(
                    Builtin::IncompatibleClassChangeError,
                    format_args!(
                        "{} is not a permitted direct subtype of {}",
                        file.name, file_of_parent.name,
                    ),
                )
                .into());
            }
        }
        let mut fields = self.layouts[parent as usize].fields.clone();
        for field in file
            .fields
            .iter()
            .filter(|field| field.access & STATIC == 0)
        {
            ensure!(
                file.access & INTERFACE == 0,
                "interface fields must be static"
            );
            fields.push(FieldType {
                element_type: StorageType::Val(storage_type(&field.descriptor)?),
                mutable: true,
            });
        }
        let superinterfaces = self.collect_superinterfaces(parent, &interfaces);
        self.indices.insert(file.name.clone(), self.count());
        self.layouts.push(Layout {
            file: Some(Rc::new(file)),
            builtin: None,
            hidden: None,
            parent: Some(parent),
            interfaces,
            superinterfaces,
            fields,
            array: None,
        });
        Ok(())
    }

    pub fn define_lambda(&mut self, owner: u32, interfaces: Vec<u32>, captures: &[Value]) -> u32 {
        self.define_hidden(owner, "Lambda", interfaces, captures)
    }

    pub fn define_hidden(
        &mut self,
        owner: u32,
        kind: &str,
        interfaces: Vec<u32>,
        captures: &[Value],
    ) -> u32 {
        let id = self.count();
        let name = format!("{}$${kind}${id}", self.name(owner));
        let superinterfaces = self.collect_superinterfaces(OBJECT, &interfaces);
        self.layouts.push(Layout {
            file: None,
            builtin: None,
            hidden: Some((owner, name)),
            parent: Some(OBJECT),
            interfaces,
            superinterfaces,
            fields: captures
                .iter()
                .map(|value| FieldType {
                    element_type: StorageType::Val(value.wasm()),
                    mutable: false,
                })
                .collect(),
            array: None,
        });
        id
    }

    fn load_array(&mut self, descriptor: &str) -> Result<u32> {
        let rank = descriptor.bytes().take_while(|&byte| byte == b'[').count();
        ensure!((1..=255).contains(&rank), "invalid array rank");
        let leaf = &descriptor[rank..];
        let mut component = if let Some(name) = leaf
            .strip_prefix('L')
            .and_then(|name| name.strip_suffix(';'))
        {
            ensure!(
                !name.is_empty() && !name.contains([';', '[']),
                "invalid array component in {descriptor}"
            );
            Component::Reference(self.load(name)?)
        } else {
            let &[byte] = leaf.as_bytes() else {
                anyhow::bail!("invalid array descriptor {descriptor}");
            };
            Value::from_descriptor(byte)?;
            Component::Primitive(byte)
        };
        let interfaces = vec![
            self.load_builtin(Builtin::Cloneable),
            self.load_builtin(Builtin::Serializable),
        ];
        for index in (0..rank).rev() {
            let name = &descriptor[index..];
            let id = if let Some(&id) = self.indices.get(name) {
                id
            } else {
                if matches!(component, Component::Reference(_)) && self.reference_array.is_none() {
                    self.reference_array = Some(self.layouts.len() as u32);
                    self.layouts.push(Layout {
                        file: None,
                        builtin: None,
                        hidden: None,
                        parent: None,
                        interfaces: Vec::new(),
                        superinterfaces: BTreeSet::new(),
                        fields: Vec::new(),
                        array: None,
                    });
                }
                let id = self.layouts.len() as u32;
                self.layouts.push(Layout {
                    file: None,
                    builtin: None,
                    hidden: None,
                    parent: Some(OBJECT),
                    interfaces: interfaces.clone(),
                    superinterfaces: interfaces.iter().copied().collect(),
                    fields: Vec::new(),
                    array: Some((name.into(), component)),
                });
                self.indices.insert(name.into(), id);
                id
            };
            component = Component::Reference(id);
        }
        Ok(self.indices[descriptor])
    }

    /// Runtime-defined array classes share this distinct reference-array type.
    pub fn define_dynamic_array(&mut self) -> Result<u32> {
        if let Some(id) = self.dynamic_array {
            return Ok(id);
        }
        let object_array = self.load("[Ljava/lang/Object;")?;
        let id = self.count();
        self.layouts.push(Layout {
            file: None,
            builtin: None,
            hidden: None,
            parent: Some(OBJECT),
            interfaces: self.interfaces(object_array).to_vec(),
            superinterfaces: self.superinterfaces(object_array).clone(),
            fields: Vec::new(),
            array: Some((
                "javawc/internal/DynamicReferenceArray".into(),
                Component::Reference(OBJECT),
            )),
        });
        self.dynamic_array = Some(id);
        Ok(id)
    }

    fn read(&mut self, class: &str) -> Result<ClassFile> {
        ensure!(
            !class.starts_with("java/"),
            "{class} requires the Java standard library runtime"
        );
        let name = format!("{class}.class");
        let mut selected = Vec::new();
        for (unit_index, unit) in self.archive.units().iter().enumerate() {
            if unit.scope == Scope::WebRoot {
                continue;
            }
            let Ok(index) = unit.entries.binary_search_by(|entry| entry.name.cmp(&name)) else {
                continue;
            };
            ensure!(
                unit.scope != Scope::Launcher,
                "{class} requires Spring Boot launcher class loading"
            );
            selected.push((unit_index, index, unit.path.clone()));
        }
        let mut declarations: Vec<ClassFile> = Vec::new();
        for (unit, index, path) in selected {
            let bytes = self.archive.read_entry(unit, index)?;
            let parsed = if self.remap_servlet {
                ClassFile::read_with_servlet_namespace(&bytes, self.target, self.preview, true)
            } else {
                ClassFile::read(&bytes, self.target, self.preview)
            }
            .with_context(|| format!("{path}/{name}"))?;
            ensure!(
                parsed.name == class,
                "{name} declares class {}",
                parsed.name
            );
            if parsed.runtime_binding {
                declarations.push(parsed);
                continue;
            }
            ensure!(
                declarations
                    .iter()
                    .all(|declaration| declaration.matches_declaration(&parsed)),
                "JavaWC implementation does not match the virtual class declaration for {class}"
            );
            self.origins.insert(class.to_owned(), unit);
            return Ok(parsed);
        }
        if declarations.is_empty() {
            return Err(LinkageFailure::missing_class(class).into());
        }
        anyhow::bail!(
            "{class} is a virtual class declaration and requires its linked JavaWC implementation"
        )
    }

    pub fn nest_host(&mut self, class: u32) -> u32 {
        if let Some(name) = self.file(class).and_then(|file| file.nest_host.clone())
            && package(&name) == package(self.name(class))
        {
            let _ = self.load(&name);
        }
        self.loaded_nest_host(class)
    }

    fn loaded_nest_host(&self, class: u32) -> u32 {
        let Some(member) = self.file(class) else {
            return class;
        };
        let Some(name) = &member.nest_host else {
            return class;
        };
        if package(name) == package(&member.name)
            && let Some(host) = self.loaded(name)
            && self
                .file(host)
                .is_some_and(|file| file.nest_members.contains(&member.name))
        {
            host
        } else {
            class
        }
    }
}

impl<R> Classes<R> {
    /// Allocates a shallow copy of the receiver with the same concrete layout.
    pub fn clone_body(
        &self,
        cloneable: u32,
        array_clone: u32,
        mut code: Vec<W<'static>>,
        failure: Vec<W<'static>>,
    ) -> Body {
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(super::arrays::ARRAY_HEAP),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(array_clone),
            W::Return,
            W::End,
        ]);
        // The loader lays out every superclass before its subclasses. Test the
        // most derived layouts first because WasmGC reference tests accept subtypes.
        for class in (0..self.count())
            .rev()
            .filter(|&class| self.is_assignable(class, cloneable))
        {
            if self.component(class).is_some() || self.access(class) & (ABSTRACT | INTERFACE) != 0 {
                continue;
            }
            let heap = HeapType::Concrete(class);
            code.extend([
                W::LocalGet(0),
                W::RefTestNonNull(heap),
                W::If(BlockType::Empty),
            ]);
            code.extend([W::LocalGet(0), W::RefCastNonNull(heap), W::LocalSet(1)]);
            for (index, field) in self.layouts[class as usize].fields.iter().enumerate() {
                let field_index = index as u32;
                code.extend([
                    W::LocalGet(1),
                    W::RefCastNonNull(heap),
                    match field.element_type {
                        StorageType::Val(_) => W::StructGet {
                            struct_type_index: class,
                            field_index,
                        },
                        _ => W::StructGetU {
                            struct_type_index: class,
                            field_index,
                        },
                    },
                ]);
            }
            code.extend([W::StructNew(class), W::Return, W::End]);
        }
        code.extend(failure);
        code.push(W::End);
        Body::new([PAYLOAD], code)
    }
}

impl<R> Classes<R> {
    pub fn load_builtin(&mut self, builtin: Builtin) -> u32 {
        use super::language::Class::{Module, ModuleLayer, RuntimeVersion};
        if let Some(&id) = self.indices.get(builtin.name()) {
            return id;
        }
        let parent = self.load_builtin(builtin.parent().expect("Object is registered first"));
        let interfaces: Vec<_> = super::declarations::interfaces(builtin, self.target.release())
            .into_iter()
            .map(|interface| self.load_builtin(interface))
            .collect();
        let superinterfaces = self.collect_superinterfaces(parent, &interfaces);
        let mut fields = self.layouts[parent as usize].fields.clone();
        let extra: &[_] = match builtin {
            Builtin::Throwable => THROWABLE_FIELDS,
            Builtin::LoggingLevel => super::logging::FIELDS,
            Builtin::Reference(class) => class.fields(),
            Builtin::Text(class) => class.fields(),
            Builtin::MissingResourceException => &[PAYLOAD, PAYLOAD],
            Builtin::StackTraceElement => super::stack_trace::ELEMENT_FIELDS,
            Builtin::TracePrintVisit => &[PAYLOAD, PAYLOAD],
            Builtin::MonitorEntry => super::monitor::FIELDS,
            Builtin::String => &[PAYLOAD],
            Builtin::Thread => super::threads::FIELDS,
            Builtin::File => &[PAYLOAD, PAYLOAD],
            Builtin::NioPath(class) => class.fields(),
            Builtin::CommandLine(class) => class.fields(),
            Builtin::IoException(class) => class.fields(),
            Builtin::AbstractStringBuilder => &[PAYLOAD, ValType::I32, ValType::I32],
            Builtin::StringJoiner => super::joiner::FIELDS,
            Builtin::Class => &[
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
            ],
            Builtin::RecordComponent => super::reflection::RECORD_COMPONENT_FIELDS,
            Builtin::Date => &[ValType::I64],
            Builtin::Calendar(class) => class.fields(),
            Builtin::Annotation(class) => class.fields(),
            Builtin::Generic(class) => class.fields(),
            Builtin::Compiler(class) => class.fields(),
            Builtin::FormatError(crate::wasm::archive_runtime::formatter::Error::Format) => {
                &[ValType::I32, PAYLOAD]
            }
            Builtin::AccessibleObject => &[ValType::I32, ValType::I32],
            Builtin::Executable => &[PAYLOAD],
            Builtin::ReflectParameter => super::reflection::parameters::FIELDS,
            Builtin::Method => &[
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
            ],
            Builtin::Enum => &[PAYLOAD, ValType::I32],
            Builtin::Language(super::language::Class::Package) => &super::language::package::FIELDS,
            Builtin::Language(Module) => &[PAYLOAD, PAYLOAD, ValType::I32],
            Builtin::Language(ModuleLayer | super::language::Class::Configuration) => {
                &[ValType::I32, PAYLOAD, PAYLOAD]
            }
            Builtin::Language(super::language::Class::ResolvedModule) => {
                super::language::configuration::RESOLVED_FIELDS
            }
            Builtin::Language(super::language::Class::ModuleDescriptor) => {
                super::language::module_metadata::DESCRIPTOR_FIELDS
            }
            Builtin::Language(super::language::Class::ModuleDirective(_)) => {
                super::language::module_metadata::DIRECTIVE_FIELDS
            }
            Builtin::Language(super::language::Class::ModuleVersion) => &[PAYLOAD],
            Builtin::Language(super::language::Class::ModuleReference) => &[PAYLOAD, PAYLOAD],
            Builtin::Language(super::language::Class::ModuleReferenceImpl) => &[ValType::I32],
            Builtin::Language(super::language::Class::ArchiveModuleReader) => &[ValType::I32; 2],
            Builtin::Language(RuntimeVersion) => &[PAYLOAD, PAYLOAD],
            Builtin::Language(super::language::Class::KeyComparator) => {
                &[ValType::I32, PAYLOAD, PAYLOAD]
            }
            Builtin::ClassLoader => super::resource::LOADER_FIELDS,
            Builtin::FilterOutputStream => &[super::exceptions::PAYLOAD],
            Builtin::PrintStream => super::print_stream::FIELDS,
            Builtin::Formatter(class) => class.fields(),
            Builtin::Url => &[ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD],
            Builtin::SecurityDomain(class) => class.fields(),
            Builtin::UrlConnection => &[PAYLOAD],
            Builtin::ArchiveInputStream => &[ValType::I32; 4],
            Builtin::ByteArrayInputStream => &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32],
            Builtin::FilterInputStream => &[PAYLOAD],
            Builtin::BufferedInputStream => super::resource::buffered::FIELDS,
            Builtin::WasiInputStream => &[ValType::I32],
            Builtin::DecodedInput => super::resource::decoded_input::FIELDS,
            Builtin::DigestInputStream => &[PAYLOAD, ValType::I32],
            Builtin::Collections(class) => class.fields(),
            Builtin::Streams(class) => class.fields(),
            Builtin::Services(class) => class.fields(),
            Builtin::Http(class) => class.fields(),
            Builtin::Concurrent(class) => class.fields(),
            Builtin::Servlet(class) => class.fields(),
            Builtin::Document(class) => class.fields(),
            Builtin::Writer(class) => class.fields(),
            Builtin::Crypto(class) => class.fields(),
            Builtin::Nio(class) => class.fields(),
            _ => &[],
        };
        fields.extend(extra.iter().map(|&ty| FieldType {
            element_type: StorageType::Val(ty),
            mutable: true,
        }));
        if let Builtin::Wrapper(primitive) = builtin
            && let Some(value) = primitive.value()
        {
            fields.push(FieldType {
                element_type: StorageType::Val(value.wasm()),
                mutable: true,
            });
        }
        let id = self.layouts.len() as u32;
        self.layouts.push(Layout {
            file: None,
            builtin: Some(builtin),
            hidden: None,
            parent: Some(parent),
            interfaces,
            superinterfaces,
            fields,
            array: None,
        });
        self.indices.insert(builtin.name().into(), id);
        id
    }

    pub fn builtin(&self, class: u32) -> Option<Builtin> {
        self.layouts[class as usize].builtin
    }

    pub fn builtin_method(
        &self,
        class: u32,
        name: &str,
        descriptor: &str,
    ) -> Option<BuiltinMethod> {
        let method = self.builtin(class)?.method(name, descriptor)?;
        (method.since() <= self.target.release()).then_some(method)
    }

    pub fn count(&self) -> u32 {
        self.layouts.len() as u32
    }

    pub fn file(&self, class: u32) -> Option<Rc<ClassFile>> {
        self.layouts[class as usize].file.clone()
    }

    pub fn name(&self, class: u32) -> &str {
        let layout = &self.layouts[class as usize];
        if let Some((_, name)) = &layout.hidden {
            return name;
        }
        if let Some((name, _)) = &layout.array {
            return name;
        }
        layout.file.as_ref().map_or_else(
            || self.builtin(class).map_or(OBJECT_NAME, Builtin::name),
            |file| &file.name,
        )
    }

    pub fn defining_class(&self, class: u32) -> u32 {
        self.layouts[class as usize]
            .hidden
            .as_ref()
            .map_or(class, |(owner, _)| *owner)
    }

    pub fn binary_name(&self, class: u32) -> String {
        let mut name = self.name(class).replace('/', ".");
        if self.defining_class(class) != class {
            name.push_str(&format!("/0x{class:x}"));
        }
        name
    }

    pub fn simple_name(&self, class: u32) -> String {
        let component = match self.component(class) {
            Some(Component::Reference(component)) => Some(self.simple_name(component)),
            Some(Component::Primitive(descriptor)) => Some(
                super::boxing::Primitive::of(descriptor)
                    .expect("primitive array component")
                    .name()
                    .to_owned(),
            ),
            None => None,
        };
        if let Some(component) = component {
            return format!("{component}[]");
        }
        if let Some(file) = self.file(class) {
            return file.simple_name.clone();
        }
        if self.defining_class(class) != class {
            let name = self.binary_name(class);
            return name.rsplit('.').next().unwrap_or(&name).to_owned();
        }
        let binary = self.name(class).rsplit('/').next().unwrap_or(OBJECT_NAME);
        let simple = binary.rsplit('$').next().unwrap_or(binary);
        if simple.bytes().all(|name| name.is_ascii_digit()) {
            String::new()
        } else {
            simple.to_owned()
        }
    }

    pub fn access(&self, class: u32) -> u16 {
        if let Some(builtin) = self.builtin(class) {
            return super::declarations::access(builtin, self.target.release());
        }
        if self.layouts[class as usize].hidden.is_some() {
            return FINAL | 0x1000;
        }
        if let Some(component) = self.component(class) {
            let access = match component {
                Component::Primitive(_) => PUBLIC,
                Component::Reference(component) => self.access(component) & PUBLIC,
            };
            return access | FINAL;
        }
        self.layouts[class as usize]
            .file
            .as_ref()
            .map_or(PUBLIC, |file| file.access)
    }

    pub fn parent(&self, class: u32) -> Option<u32> {
        self.layouts[class as usize].parent
    }

    pub fn ancestors(&self, class: u32) -> impl Iterator<Item = u32> {
        std::iter::successors(Some(class), |&current| self.parent(current))
    }

    pub fn is_subclass(&self, class: u32, base: u32) -> bool {
        self.ancestors(class).any(|ancestor| ancestor == base)
    }

    pub fn component(&self, class: u32) -> Option<Component> {
        self.layouts[class as usize]
            .array
            .as_ref()
            .map(|(_, component)| *component)
    }

    pub fn reference_array(&self) -> Option<u32> {
        self.reference_array
    }

    pub fn java_types(&self) -> impl Iterator<Item = u32> {
        (0..self.count()).filter(move |&class| {
            Some(class) != self.reference_array
                && Some(class) != self.dynamic_array
                && !self.is_interface(class)
        })
    }

    pub fn is_interface(&self, class: u32) -> bool {
        let layout = &self.layouts[class as usize];
        layout.builtin.is_some_and(Builtin::is_interface)
            || layout
                .file
                .as_ref()
                .is_some_and(|file| file.access & INTERFACE != 0)
    }

    pub fn interfaces(&self, class: u32) -> &[u32] {
        &self.layouts[class as usize].interfaces
    }

    pub fn superinterfaces(&self, class: u32) -> &BTreeSet<u32> {
        &self.layouts[class as usize].superinterfaces
    }

    fn collect_superinterfaces(&self, parent: u32, interfaces: &[u32]) -> BTreeSet<u32> {
        let mut all = self.superinterfaces(parent).clone();
        for &interface in interfaces {
            all.insert(interface);
            all.extend(self.superinterfaces(interface));
        }
        all
    }

    pub fn is_assignable(&self, class: u32, target: u32) -> bool {
        if self.is_interface(target) {
            return class == target || self.superinterfaces(class).contains(&target);
        }
        match (self.component(class), self.component(target)) {
            (Some(Component::Reference(actual)), Some(Component::Reference(expected))) => {
                self.is_assignable(actual, expected)
            }
            (Some(actual), Some(expected)) => actual == expected,
            _ => self.is_subclass(class, target),
        }
    }

    pub fn verification_assignable(&self, class: u32, target: u32) -> bool {
        match (self.component(class), self.component(target)) {
            (Some(Component::Reference(actual)), Some(Component::Reference(expected))) => {
                self.verification_assignable(actual, expected)
            }
            (None, None) if self.is_interface(target) => true,
            _ => self.is_assignable(class, target),
        }
    }

    pub fn array_element_class(&self, mut class: u32) -> Option<u32> {
        while let Some(component) = self.component(class) {
            match component {
                Component::Primitive(_) => return None,
                Component::Reference(element) => class = element,
            }
        }
        Some(class)
    }

    pub fn allocate(&self, class: u32) -> Result<()> {
        ensure!(
            self.component(class).is_none(),
            "new cannot allocate an array class"
        );
        ensure!(
            self.access(class) & (ABSTRACT | INTERFACE) == 0,
            "cannot allocate abstract class {}",
            self.name(class)
        );
        Ok(())
    }

    pub fn field_index(&self, class: u32, local: usize) -> u32 {
        let inherited = self
            .parent(class)
            .map_or(0, |parent| self.layouts[parent as usize].fields.len());
        (inherited + local) as u32
    }

    pub fn field_types(&self, class: u32) -> impl Iterator<Item = ValType> + '_ {
        self.layouts[class as usize]
            .fields
            .iter()
            .map(|field| match field.element_type {
                StorageType::Val(ty) => ty,
                StorageType::I8 | StorageType::I16 => ValType::I32,
            })
    }

    pub fn emit(&self, types: &mut TypeSection, identity: bool) {
        // Distinct positions in the same recursive group preserve Java's
        // class identity even when sibling structs have identical fields.
        types
            .ty()
            .rec(self.layouts.iter().enumerate().map(|(index, layout)| {
                let class = index as u32;
                let reference_storage = Some(class) == self.reference_array;
                let (inner, parent) = if let Some((_, component)) = layout.array.as_ref() {
                    (
                        CompositeInnerType::Array(ArrayType(FieldType {
                            element_type: component.storage(),
                            mutable: true,
                        })),
                        matches!(component, Component::Reference(_))
                            .then_some(self.reference_array)
                            .flatten(),
                    )
                } else if reference_storage {
                    (
                        CompositeInnerType::Array(ArrayType(FieldType {
                            element_type: StorageType::Val(ValType::Ref(RefType::EQREF)),
                            mutable: true,
                        })),
                        None,
                    )
                } else {
                    (
                        CompositeInnerType::Struct(StructType {
                            fields: identity
                                .then_some(FieldType {
                                    element_type: StorageType::Val(super::identity::HEADER_TYPE),
                                    mutable: true,
                                })
                                .into_iter()
                                .chain(layout.fields.iter().copied())
                                .collect(),
                        }),
                        layout.parent,
                    )
                };
                SubType {
                    is_final: !reference_storage && self.access(class) & FINAL != 0,
                    supertype_idxs: parent.into_iter().collect(),
                    composite_type: CompositeType {
                        inner,
                        shared: false,
                        descriptor: None,
                        describes: None,
                    },
                }
            }));
    }
}

fn storage_type(descriptor: &str) -> Result<ValType> {
    if descriptor.starts_with(['L', '[']) {
        return Ok(ValType::Ref(RefType::EQREF));
    }
    let &[primitive] = descriptor.as_bytes() else {
        anyhow::bail!("invalid field descriptor {descriptor}");
    };
    Ok(Value::from_descriptor(primitive)?.wasm())
}

pub(super) fn package(class: &str) -> &str {
    class.rsplit_once('/').map_or("", |(package, _)| package)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use wasm_encoder::{
        CodeSection, ExportKind, ExportSection, Function, FunctionSection, HeapType,
        Instruction as W, Module,
    };

    use super::*;

    #[test]
    fn distinguishes_gc_classes_with_identical_fields() {
        let zip = zip::ZipWriter::new(Cursor::new(Vec::new()))
            .finish()
            .unwrap();
        let archive = BinaryArchive::open(zip, JavaVersion::Java8, false).unwrap();
        let mut classes = Classes::new(archive, JavaVersion::Java8, false);
        for _ in 0..2 {
            classes.layouts.push(Layout {
                file: None,
                builtin: None,
                hidden: None,
                parent: Some(OBJECT),
                interfaces: Vec::new(),
                superinterfaces: BTreeSet::new(),
                fields: Vec::new(),
                array: None,
            });
        }
        let mut types = TypeSection::new();
        classes.emit(&mut types, false);
        types.ty().function([], [ValType::I32; 3]);
        let mut functions = FunctionSection::new();
        functions.function(classes.count());
        let mut body = Function::new([]);
        for candidate in [1, 2, OBJECT] {
            body.instruction(&W::StructNewDefault(1));
            body.instruction(&W::RefTestNonNull(HeapType::Concrete(candidate)));
        }
        body.instruction(&W::End);
        let mut code = CodeSection::new();
        code.function(&body);
        let mut exports = ExportSection::new();
        exports.export("test", ExportKind::Func, 0);
        let mut module = Module::new();
        module
            .section(&types)
            .section(&functions)
            .section(&exports)
            .section(&code);
        let engine = wasmtime::Engine::default();
        let module = wasmtime::Module::new(&engine, module.finish()).unwrap();
        let mut store = wasmtime::Store::new(&engine, ());
        let instance = wasmtime::Instance::new(&mut store, &module, &[]).unwrap();
        let test = instance
            .get_typed_func::<(), (i32, i32, i32)>(&mut store, "test")
            .unwrap();
        assert_eq!(test.call(&mut store, ()).unwrap(), (1, 0, 1));
    }
}

//! AOT tables for declaration annotations and inherited class annotations.

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    io::{Read, Seek},
};

use anyhow::{Result, ensure};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use super::{Class, instances::Instances, presence};
use crate::{
    java::classfile::RuntimeAnnotation,
    wasm::{
        bytecode::{
            Body, Value,
            classes::Classes,
            exceptions::{Builtin, PAYLOAD, throw_new, throw_new_with_message},
            link::{Linker, PackageLocation},
            reflection::{Kind, Member},
        },
        dynamic_class::CLASS_ID_BASE,
    },
};

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Source {
    Class,
    InheritedClass,
    Member,
    RecordComponent,
    Package,
    Module,
    DefaultValue,
}

pub(in crate::wasm::bytecode) struct Declarations {
    array: u32,
    empty: u32,
    malformed: u32,
    dynamic: u32,
    class_enabled: bool,
    member_enabled: bool,
    component_enabled: bool,
    package_enabled: bool,
    module_enabled: bool,
    modules_scanned: bool,
    defaults_enabled: bool,
    classes: BTreeSet<u32>,
    members: usize,
    class_rows: BTreeMap<u32, Row>,
    member_rows: BTreeMap<u32, Row>,
    records: BTreeSet<u32>,
    component_rows: BTreeMap<(u32, u32), Row>,
    packages: BTreeSet<u32>,
    package_rows: BTreeMap<u32, Row>,
    module_rows: BTreeMap<u32, Row>,
    default_members: usize,
    default_values: BTreeMap<u32, std::result::Result<Vec<W<'static>>, u32>>,
}

enum Row {
    Cached {
        global: u32,
        annotations: Vec<LinkedAnnotation>,
    },
    Malformed(u32),
}

struct LinkedAnnotation {
    ty: u32,
    inherited: bool,
    instance: Vec<W<'static>>,
}

impl Declarations {
    pub(in crate::wasm::bytecode) fn new<R: Read + Seek>(
        array: u32,
        linker: &mut Linker<R>,
    ) -> Self {
        Self {
            array,
            empty: linker.empty_annotations(),
            malformed: linker.exception(Builtin::Annotation(Class::FormatError)),
            dynamic: linker.exception(Builtin::UnsupportedOperationException),
            class_enabled: false,
            member_enabled: false,
            component_enabled: false,
            package_enabled: false,
            module_enabled: false,
            modules_scanned: false,
            defaults_enabled: false,
            classes: BTreeSet::new(),
            members: 0,
            class_rows: BTreeMap::new(),
            member_rows: BTreeMap::new(),
            records: BTreeSet::new(),
            component_rows: BTreeMap::new(),
            packages: BTreeSet::new(),
            package_rows: BTreeMap::new(),
            module_rows: BTreeMap::new(),
            default_members: 0,
            default_values: BTreeMap::new(),
        }
    }

    pub(in crate::wasm::bytecode) fn enable(&mut self, source: Source) {
        match source {
            Source::Class | Source::InheritedClass => self.class_enabled = true,
            Source::Member => self.member_enabled = true,
            Source::RecordComponent => self.component_enabled = true,
            Source::Package => self.package_enabled = true,
            Source::Module => self.module_enabled = true,
            Source::DefaultValue => self.defaults_enabled = true,
        }
    }

    pub(in crate::wasm::bytecode) fn scan<R: Read + Seek>(
        &mut self,
        members: &[Member],
        linker: &mut Linker<R>,
    ) {
        let mut instances = std::mem::take(&mut linker.annotation_instances);
        if self.class_enabled {
            for owner in linker.reflected_classes() {
                if !self.classes.insert(owner) {
                    continue;
                }
                let annotations = if let Some(file) = linker.classes.file(owner) {
                    file.runtime_annotations(|_| true)
                } else if let Some(Builtin::Annotation(class)) = linker.classes.builtin(owner) {
                    Ok(
                        presence::platform_annotations(class, linker.classes.target_release())
                            .unwrap_or_default(),
                    )
                } else {
                    Ok(Vec::new())
                };
                if let Some(row) = link_row(self.array, annotations, &mut instances, linker) {
                    self.class_rows.insert(owner, row);
                }
            }
        }
        if self.member_enabled {
            for (id, member) in members.iter().enumerate().skip(self.members) {
                let annotations = linker.classes.file(member.owner).map_or_else(
                    || Ok(Vec::new()),
                    |file| {
                        file.runtime_member_annotations(
                            &member.reference.name,
                            &member.reference.descriptor,
                            member.kind == Kind::Field,
                        )
                    },
                );
                if let Some(row) = link_row(self.array, annotations, &mut instances, linker) {
                    self.member_rows.insert(id as u32, row);
                }
            }
            self.members = members.len();
        }
        if self.component_enabled {
            for owner in linker.reflected_classes() {
                if !self.records.insert(owner) {
                    continue;
                }
                let Some(file) = linker.classes.file(owner) else {
                    continue;
                };
                let Some(components) = file.record_components() else {
                    continue;
                };
                let annotations: Vec<_> = components
                    .iter()
                    .map(|component| file.runtime_component_annotations(component))
                    .collect();
                for (index, annotations) in annotations.into_iter().enumerate() {
                    if let Some(row) = link_row(self.array, annotations, &mut instances, linker) {
                        self.component_rows.insert((owner, index as u32), row);
                    }
                }
            }
        }
        if self.package_enabled {
            for (id, name, location) in linker.linked_packages() {
                if !self.packages.insert(id) || name.is_empty() {
                    continue;
                }
                let class = format!("{name}/package-info");
                let annotations = match location {
                    PackageLocation::Platform => continue,
                    PackageLocation::ClassPath => linker.classes.classpath_annotations(&class),
                    PackageLocation::Module(unit) => linker
                        .classes
                        .archive_annotations(unit, &class)
                        .map(Option::unwrap_or_default),
                };
                if let Some(row) = link_row(self.array, annotations, &mut instances, linker) {
                    self.package_rows.insert(id, row);
                }
            }
        }
        if self.module_enabled && !self.modules_scanned {
            let modules: Vec<_> = linker
                .classes
                .archive_modules()
                .iter()
                .map(|(&unit, descriptor)| {
                    (unit, linker.classes.module_id(&descriptor.name) as u32)
                })
                .collect();
            for (unit, id) in modules {
                let annotations = linker
                    .classes
                    .archive_annotations(unit, "module-info")
                    .map(Option::unwrap_or_default);
                if let Some(row) = link_row(self.array, annotations, &mut instances, linker) {
                    self.module_rows.insert(id, row);
                }
            }
            self.modules_scanned = true;
        }
        if self.defaults_enabled {
            for (id, member) in members.iter().enumerate().skip(self.default_members) {
                if member.kind != Kind::Method {
                    continue;
                }
                let value = instances.default_value(
                    member.owner,
                    &member.reference.name,
                    &member.reference.descriptor,
                    linker,
                );
                match value {
                    Ok(Some(code)) => {
                        self.default_values.insert(id as u32, Ok(code));
                    }
                    Ok(None) => {}
                    Err(error) => {
                        let message = error.to_string().encode_utf16().collect::<Vec<_>>();
                        self.default_values
                            .insert(id as u32, Err(linker.string_literal(&message).1));
                    }
                }
            }
            self.default_members = members.len();
        }
        linker.annotation_instances = instances;
    }

    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        &self,
        source: Source,
        classes: &Classes<R>,
        declared_class: Option<u32>,
    ) -> Body {
        let mut code = Vec::new();
        if source == Source::DefaultValue {
            for (&id, value) in &self.default_values {
                begin_row(id, &mut code);
                match value {
                    Ok(value) => {
                        code.extend(value.iter().cloned());
                        code.push(W::Return);
                    }
                    Err(message) => {
                        throw_new_with_message(self.malformed, W::Call(*message), &mut code)
                    }
                }
                code.push(W::End);
            }
            code.extend([W::RefNull(crate::wasm::bytecode::link::NULL_REF), W::End]);
            return Body::new([], code);
        }
        if !matches!(source, Source::Module | Source::Package) {
            code.push(W::LocalGet(0));
            if source == Source::Member {
                code.extend([W::I32Const(0), W::I32LtS]);
            } else {
                code.extend([
                    W::I32Const(CLASS_ID_BASE),
                    W::I32GeS,
                    W::LocalGet(0),
                    W::I32Const(i32::MAX),
                    W::I32Ne,
                    W::I32And,
                ]);
            }
            code.push(W::If(BlockType::Empty));
            code.extend(throw_new(self.dynamic));
            code.push(W::End);
        }

        if let Source::InheritedClass = source {
            self.emit_inherited(
                classes,
                declared_class.expect("declared class rows"),
                &mut code,
            );
        } else if source == Source::RecordComponent {
            for (&(owner, index), row) in &self.component_rows {
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(owner as i32),
                    W::I32Eq,
                    W::LocalGet(1),
                    W::I32Const(index as i32),
                    W::I32Eq,
                    W::I32And,
                    W::If(BlockType::Empty),
                ]);
                self.emit_row(row, &mut code);
                code.push(W::End);
            }
        } else {
            let rows = match source {
                Source::Member => &self.member_rows,
                Source::Package => &self.package_rows,
                Source::Module => &self.module_rows,
                _ => &self.class_rows,
            };
            if source == Source::Class {
                for &class in &self.classes {
                    if let Some(error) = self.class_error(class, classes) {
                        begin_row(class, &mut code);
                        throw_new_with_message(self.malformed, W::Call(error), &mut code);
                        code.push(W::End);
                    }
                }
            }
            for (&id, row) in rows {
                if source != Source::Class || matches!(row, Row::Cached { .. }) {
                    begin_row(id, &mut code);
                    self.emit_row(row, &mut code);
                    code.push(W::End);
                }
            }
        }
        code.extend([W::Call(self.empty), W::End]);
        Body::new((source == Source::InheritedClass).then_some(PAYLOAD), code)
    }

    fn emit_row(&self, row: &Row, code: &mut Vec<W<'static>>) {
        match row {
            Row::Malformed(error) => throw_new_with_message(self.malformed, W::Call(*error), code),
            Row::Cached {
                global,
                annotations,
            } => {
                code.extend([W::GlobalGet(*global), W::RefIsNull, W::If(BlockType::Empty)]);
                for annotation in annotations {
                    code.extend(annotation.instance.iter().cloned());
                }
                code.extend([
                    W::ArrayNewFixed {
                        array_type_index: self.array,
                        array_size: annotations.len() as u32,
                    },
                    W::GlobalSet(*global),
                    W::End,
                    W::GlobalGet(*global),
                    W::Return,
                ]);
            }
        }
    }

    fn class_error<R: Read + Seek>(&self, class: u32, classes: &Classes<R>) -> Option<u32> {
        classes.ancestors(class).find_map(|id| {
            self.class_rows.get(&id).and_then(|row| match row {
                Row::Malformed(error) => Some(*error),
                Row::Cached { .. } => None,
            })
        })
    }

    fn emit_inherited<R: Read + Seek>(
        &self,
        classes: &Classes<R>,
        declared: u32,
        code: &mut Vec<W<'static>>,
    ) {
        for &class in &self.classes {
            if let Some(error) = self.class_error(class, classes) {
                begin_row(class, code);
                throw_new_with_message(self.malformed, W::Call(error), code);
                code.push(W::End);
                continue;
            }
            let hierarchy: Vec<_> = classes.ancestors(class).collect();
            let mut table: indexmap::IndexMap<u32, (u32, u32)> = indexmap::IndexMap::new();
            for owner in hierarchy.into_iter().rev() {
                let Some(Row::Cached { annotations, .. }) = self.class_rows.get(&owner) else {
                    continue;
                };
                for (index, annotation) in annotations.iter().enumerate() {
                    if owner == class || annotation.inherited {
                        table.insert(annotation.ty, (owner, index as u32));
                    }
                }
            }
            if table.is_empty() {
                continue;
            }
            begin_row(class, code);
            if table
                .values()
                .enumerate()
                .all(|(index, &(owner, entry))| owner == class && entry == index as u32)
            {
                code.extend([W::I32Const(class as i32), W::Call(declared)]);
            } else {
                let mut previous = None;
                for &(owner, index) in table.values() {
                    if previous != Some(owner) {
                        code.extend([W::I32Const(owner as i32), W::Call(declared), W::LocalSet(1)]);
                        previous = Some(owner);
                    }
                    code.extend([
                        W::LocalGet(1),
                        W::RefCastNonNull(HeapType::Concrete(self.array)),
                        W::I32Const(index as i32),
                        W::ArrayGet(self.array),
                    ]);
                }
                code.push(W::ArrayNewFixed {
                    array_type_index: self.array,
                    array_size: table.len() as u32,
                });
            }
            code.extend([W::Return, W::End]);
        }
    }
}

fn link_row<R: Read + Seek>(
    array: u32,
    annotations: Result<Vec<RuntimeAnnotation>>,
    instances: &mut Instances,
    linker: &mut Linker<R>,
) -> Option<Row> {
    let result =
        annotations.and_then(|annotations| link_entries(annotations.iter(), instances, linker));
    match result {
        Ok(annotations) if annotations.is_empty() => None,
        Ok(annotations) => Some(Row::Cached {
            global: linker.global(Value::Ref(array)),
            annotations,
        }),
        Err(error) => Some(Row::Malformed(
            linker
                .string_literal(&error.to_string().encode_utf16().collect::<Vec<_>>())
                .1,
        )),
    }
}

fn link_entries<'a, R: Read + Seek>(
    annotations: impl IntoIterator<Item = &'a RuntimeAnnotation>,
    instances: &mut Instances,
    linker: &mut Linker<R>,
) -> Result<Vec<LinkedAnnotation>> {
    let mut row = Vec::new();
    let mut seen = HashSet::new();
    for annotation in annotations {
        if let Some(ty) = instances.declaration(annotation, linker)? {
            ensure!(
                seen.insert(ty),
                "Duplicate annotation: {}",
                annotation.descriptor
            );
            let mut instance = Vec::new();
            let (_, inherited) = instances.policy(ty, linker)?;
            instances.emit_instance(ty, annotation, linker, &mut instance)?;
            row.push(LinkedAnnotation {
                ty,
                inherited,
                instance,
            });
        }
    }
    Ok(row)
}

pub(in crate::wasm::bytecode) fn embedded_annotations<'a, R: Read + Seek>(
    annotations: impl IntoIterator<Item = &'a RuntimeAnnotation>,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let mut instances = std::mem::take(&mut linker.annotation_instances);
    let row = link_entries(annotations, &mut instances, linker);
    linker.annotation_instances = instances;
    let row = row?;
    if row.is_empty() {
        return Ok(vec![W::Call(linker.empty_annotations())]);
    }
    let size = row.len() as u32;
    let mut code: Vec<_> = row.into_iter().flat_map(|entry| entry.instance).collect();
    code.push(W::ArrayNewFixed {
        array_type_index: linker.classes.load("[Ljava/lang/annotation/Annotation;")?,
        array_size: size,
    });
    Ok(code)
}

fn begin_row(id: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::I32Const(id as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    All { inherited: bool },
    Find { inherited: bool },
    ByType { inherited: bool },
    Present,
    DefaultValue,
}

pub(in crate::wasm::bytecode) const ACCESSORS: &[(&str, &str, Method)] = &[
    (
        "getDeclaredAnnotations",
        "()[Ljava/lang/annotation/Annotation;",
        Method::All { inherited: false },
    ),
    (
        "getAnnotations",
        "()[Ljava/lang/annotation/Annotation;",
        Method::All { inherited: true },
    ),
    (
        "getDeclaredAnnotation",
        "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
        Method::Find { inherited: false },
    ),
    (
        "getAnnotation",
        "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
        Method::Find { inherited: true },
    ),
    (
        "getDeclaredAnnotationsByType",
        "(Ljava/lang/Class;)[Ljava/lang/annotation/Annotation;",
        Method::ByType { inherited: false },
    ),
    (
        "getAnnotationsByType",
        "(Ljava/lang/Class;)[Ljava/lang/annotation/Annotation;",
        Method::ByType { inherited: true },
    ),
];

impl Method {
    pub(in crate::wasm::bytecode) fn find(
        builtin: Builtin,
        name: &str,
        descriptor: &str,
    ) -> Option<(Self, Source)> {
        if builtin == Builtin::Method
            && name == "getDefaultValue"
            && descriptor == "()Ljava/lang/Object;"
        {
            return Some((Self::DefaultValue, Source::DefaultValue));
        }
        let source = match builtin {
            Builtin::Class => Source::Class,
            Builtin::Language(crate::wasm::bytecode::language::Class::Package) => Source::Package,
            Builtin::Language(crate::wasm::bytecode::language::Class::Module) => Source::Module,
            Builtin::RecordComponent => Source::RecordComponent,
            Builtin::AccessibleObject
            | Builtin::Executable
            | Builtin::Method
            | Builtin::ReflectConstructor
            | Builtin::Field => Source::Member,
            _ => return None,
        };
        if source != Source::Class
            && name == "isAnnotationPresent"
            && descriptor == "(Ljava/lang/Class;)Z"
        {
            return Some((Self::Present, source));
        }
        Self::accessor(name, descriptor).map(|method| (method, source))
    }

    pub(in crate::wasm::bytecode) fn accessor(name: &str, descriptor: &str) -> Option<Self> {
        ACCESSORS
            .iter()
            .find_map(|&(candidate, signature, method)| {
                (candidate == name && signature == descriptor).then_some(method)
            })
    }

    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        mut source: Source,
        owner: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use crate::wasm::bytecode::{
            documents::{field, nonnull},
            language,
            reflection::{CLASS_ID, MEMBER_ID, RECORD_COMPONENT_INDEX, RECORD_COMPONENT_OWNER},
        };
        if linker.classes.builtin(owner) == Some(Builtin::AccessibleObject) {
            self.accessible_default(linker, code)?;
            return Ok(Vec::new());
        }
        if !matches!(self, Self::All { .. } | Self::DefaultValue) {
            nonnull(1, linker, code);
        }
        match source {
            Source::Class => {
                let mirror = linker.classes.load_builtin(Builtin::Class);
                if matches!(
                    self,
                    Self::All { inherited: true } | Self::Find { inherited: true }
                ) {
                    source = Source::InheritedClass;
                }
                if matches!(self, Self::ByType { inherited: true }) {
                    let read = linker.declaration_annotations(source);
                    return inherited_by_type(mirror, read, linker, code);
                }
                field(mirror, CLASS_ID, 0, code);
            }
            Source::Member | Source::DefaultValue => {
                let accessible = linker.classes.load_builtin(Builtin::AccessibleObject);
                field(accessible, MEMBER_ID, 0, code);
            }
            Source::Package => field(owner, language::package::ID, 0, code),
            Source::Module => field(owner, language::module::ID, 0, code),
            Source::RecordComponent => {
                let class = linker.classes.load_builtin(Builtin::RecordComponent);
                let mirror = linker.classes.load_builtin(Builtin::Class);
                field(class, RECORD_COMPONENT_OWNER, 0, code);
                code.extend([
                    W::RefCastNonNull(HeapType::Concrete(mirror)),
                    W::StructGet {
                        struct_type_index: mirror,
                        field_index: CLASS_ID,
                    },
                ]);
                field(class, RECORD_COMPONENT_INDEX, 0, code);
            }
            Source::InheritedClass => unreachable!("source assigned by annotation operation"),
        }
        code.push(W::Call(linker.declaration_annotations(source)));
        self.query_row(linker, code)
    }

    pub(in crate::wasm::bytecode) fn query_row<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::All { .. } => {
                let row = linker.classes.load("[Ljava/lang/annotation/Annotation;")?;
                code.extend([
                    W::LocalTee(1),
                    W::RefCastNonNull(HeapType::Concrete(row)),
                    W::ArrayLen,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(1),
                    W::Call(linker.array_helper(crate::wasm::bytecode::arrays::Helper::Clone)),
                    W::Else,
                    W::LocalGet(1),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Find { .. } | Self::Present => {
                code.extend([
                    W::LocalGet(1),
                    W::Call(linker.query_annotation(super::queries::Query::Find)),
                ]);
                if matches!(self, Self::Present) {
                    code.extend([W::RefIsNull, W::I32Eqz]);
                }
            }
            Self::ByType { .. } => {
                code.extend([
                    W::LocalGet(1),
                    W::Call(linker.query_annotation(super::queries::Query::ByType)),
                ]);
            }
            Self::DefaultValue => {}
        }
        Ok(Vec::new())
    }

    fn accessible_default<R: Read + Seek>(
        &self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        use crate::wasm::bytecode::{concat::word, documents::virtual_call};
        let (name, descriptor) = match self {
            Self::All { inherited: true } => (
                "getDeclaredAnnotations",
                "()[Ljava/lang/annotation/Annotation;",
            ),
            Self::Find { inherited: false } | Self::Present => (
                "getAnnotation",
                "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
            ),
            Self::ByType { inherited: false } => (
                "getAnnotationsByType",
                "(Ljava/lang/Class;)[Ljava/lang/annotation/Annotation;",
            ),
            _ => {
                let exception = if linker.classes.target_release() == 8 {
                    Builtin::AssertionError
                } else {
                    Builtin::UnsupportedOperationException
                };
                let message = word("All subclasses should override this method", linker);
                throw_new_with_message(linker.exception(exception), W::Call(message), code);
                return Ok(());
            }
        };
        code.push(W::LocalGet(0));
        if !matches!(self, Self::All { .. }) {
            code.push(W::LocalGet(1));
        }
        code.push(W::Call(virtual_call(
            Builtin::AccessibleObject,
            name,
            descriptor,
            linker,
        )?));
        if matches!(self, Self::Present) {
            code.extend([W::RefIsNull, W::I32Eqz]);
        }
        Ok(())
    }
}

fn inherited_by_type<R: Read + Seek>(
    receiver: u32,
    read: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::{
        arrays::ARRAY_HEAP, documents::field, link::NULL_REF, reflection::CLASS_ID,
        resource::lookup::SUPERCLASS,
    };
    use crate::wasm::dynamic_class::ANNOTATION_INHERITED;
    const POLICY: u32 = 2;
    const RESULT: u32 = 3;
    let find = linker.query_annotation(super::queries::Query::ByType);
    code.extend([
        W::LocalGet(1),
        W::RefNull(NULL_REF),
        W::Call(linker.annotation_metadata()),
        W::LocalSet(POLICY),
        W::Loop(BlockType::Empty),
    ]);
    field(receiver, CLASS_ID, 0, code);
    code.extend([
        W::Call(read),
        W::LocalGet(1),
        W::Call(find),
        W::LocalTee(RESULT),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::Return,
        W::End,
        W::LocalGet(POLICY),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend(throw_new(
        linker.exception(Builtin::Annotation(Class::FormatError)),
    ));
    code.extend([
        W::End,
        W::LocalGet(POLICY),
        W::I32Const(ANNOTATION_INHERITED),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::Return,
        W::End,
    ]);
    field(receiver, SUPERCLASS, 0, code);
    code.extend([
        W::LocalTee(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::Return,
        W::End,
        W::Br(0),
        W::End,
        W::Unreachable,
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}

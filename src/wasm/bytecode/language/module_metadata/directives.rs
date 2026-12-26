//! Java value objects for module dependencies, package grants, and services.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::{
        classfile::{BRIDGE, MANDATED, STATIC, STATIC_PHASE, SYNTHETIC, TRANSITIVE},
        module_descriptor::{Directive, DirectiveKind},
    },
    wasm::{
        archive_runtime::Import,
        bytecode::{
            collections, concat,
            documents::{field, nonnull, virtual_call},
            enums,
            exceptions::{Builtin, PAYLOAD},
            http,
            link::{Linker, NULL_REF},
            streams,
        },
    },
};

use super::{Class, ID, PARSED, cached, factory, set_of};

mod text;

const NAME: u32 = 0;
const FLAGS: u32 = 1;
const VERSION: u32 = 2;
const MEMBERS: u32 = 3;
const MEMBERS_VIEW: u32 = 4;
pub(in crate::wasm::bytecode) const DIRECTIVE_FIELDS: &[ValType] =
    &[PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD];

pub(in crate::wasm::bytecode) fn directive_class_name(kind: DirectiveKind) -> &'static str {
    match kind {
        DirectiveKind::Requires => "java/lang/module/ModuleDescriptor$Requires",
        DirectiveKind::Exports => "java/lang/module/ModuleDescriptor$Exports",
        DirectiveKind::Opens => "java/lang/module/ModuleDescriptor$Opens",
        DirectiveKind::Provides => "java/lang/module/ModuleDescriptor$Provides",
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum ModifierClass {
    Module,
    Requires,
    Exports,
    Opens,
}

impl ModifierClass {
    pub fn name(self) -> &'static str {
        match self {
            Self::Module => "java/lang/module/ModuleDescriptor$Modifier",
            Self::Requires => "java/lang/module/ModuleDescriptor$Requires$Modifier",
            Self::Exports => "java/lang/module/ModuleDescriptor$Exports$Modifier",
            Self::Opens => "java/lang/module/ModuleDescriptor$Opens$Modifier",
        }
    }

    pub fn names(self) -> &'static [&'static str] {
        match self {
            Self::Module => &["OPEN", "AUTOMATIC", "SYNTHETIC", "MANDATED"],
            Self::Requires => &["TRANSITIVE", "STATIC", "SYNTHETIC", "MANDATED"],
            Self::Exports | Self::Opens => &["SYNTHETIC", "MANDATED"],
        }
    }

    pub(super) fn masks(self) -> &'static [u16] {
        match self {
            Self::Module => &[
                super::OPEN as u16,
                super::AUTOMATIC as u16,
                SYNTHETIC,
                MANDATED,
            ],
            Self::Requires => &[TRANSITIVE, STATIC_PHASE, SYNTHETIC, MANDATED],
            Self::Exports | Self::Opens => &[SYNTHETIC, MANDATED],
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum DirectiveMethod {
    Builder(super::builder::Op),
    Name,
    RawVersion,
    Version,
    Qualified,
    Members { list: bool },
    Modifiers(ModifierClass),
    AccessFlags(i32),
    ModifierValues(ModifierClass, bool),
    Compare,
    CompareBridge,
    Equals,
    Hash,
    DescriptorValue(bool),
    Text(bool),
}

use DirectiveKind::{Exports, Opens, Provides, Requires};

impl DirectiveMethod {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::ModuleDescriptor, "toNameAndVersion", "()Ljava/lang/String;") => Self::Text(true),
        (Class::ModuleDescriptor | Class::ModuleDirective(_), "toString", "()Ljava/lang/String;") => Self::Text(false),
        (Class::ModuleDescriptor, "equals", "(Ljava/lang/Object;)Z") => Self::DescriptorValue(true),
        (Class::ModuleDescriptor, "hashCode", "()I") => Self::DescriptorValue(false),
        (Class::ModuleDirective(Requires), "name", "()Ljava/lang/String;") => Self::Name,
        (Class::ModuleDirective(Requires), "rawCompiledVersion", "()Ljava/util/Optional;") => Self::RawVersion,
        (Class::ModuleDirective(Requires), "compiledVersion", "()Ljava/util/Optional;") => Self::Version,
        (Class::ModuleDirective(Requires), "modifiers", "()Ljava/util/Set;") => Self::Modifiers(ModifierClass::Requires),
        (Class::ModuleDirective(Exports), "modifiers", "()Ljava/util/Set;") => Self::Modifiers(ModifierClass::Exports),
        (Class::ModuleDirective(Opens), "modifiers", "()Ljava/util/Set;") => Self::Modifiers(ModifierClass::Opens),
        (Class::ModuleDirective(Requires), "accessFlags", "()Ljava/util/Set;") => Self::AccessFlags(crate::java::access_flags::REQUIRES_LOCATION),
        (Class::ModuleDirective(Exports), "accessFlags", "()Ljava/util/Set;") => Self::AccessFlags(crate::java::access_flags::EXPORTS_LOCATION),
        (Class::ModuleDirective(Opens), "accessFlags", "()Ljava/util/Set;") => Self::AccessFlags(crate::java::access_flags::OPENS_LOCATION),
        (Class::ModuleDirective(Exports | Opens), "source", "()Ljava/lang/String;") => Self::Name,
        (Class::ModuleDirective(Exports | Opens), "isQualified", "()Z") => Self::Qualified,
        (Class::ModuleDirective(Exports | Opens), "targets", "()Ljava/util/Set;") => Self::Members { list: false },
        (Class::ModuleDirective(Provides), "service", "()Ljava/lang/String;") => Self::Name,
        (Class::ModuleDirective(Provides), "providers", "()Ljava/util/List;") => Self::Members { list: true },
        (Class::ModuleModifier(ModifierClass::Module), "values", "()[Ljava/lang/module/ModuleDescriptor$Modifier;") => Self::ModifierValues(ModifierClass::Module, false),
        (Class::ModuleModifier(ModifierClass::Module), "valueOf", "(Ljava/lang/String;)Ljava/lang/module/ModuleDescriptor$Modifier;") => Self::ModifierValues(ModifierClass::Module, true),
        (Class::ModuleModifier(ModifierClass::Requires), "values", "()[Ljava/lang/module/ModuleDescriptor$Requires$Modifier;") => Self::ModifierValues(ModifierClass::Requires, false),
        (Class::ModuleModifier(ModifierClass::Requires), "valueOf", "(Ljava/lang/String;)Ljava/lang/module/ModuleDescriptor$Requires$Modifier;") => Self::ModifierValues(ModifierClass::Requires, true),
        (Class::ModuleModifier(ModifierClass::Exports), "values", "()[Ljava/lang/module/ModuleDescriptor$Exports$Modifier;") => Self::ModifierValues(ModifierClass::Exports, false),
        (Class::ModuleModifier(ModifierClass::Exports), "valueOf", "(Ljava/lang/String;)Ljava/lang/module/ModuleDescriptor$Exports$Modifier;") => Self::ModifierValues(ModifierClass::Exports, true),
        (Class::ModuleModifier(ModifierClass::Opens), "values", "()[Ljava/lang/module/ModuleDescriptor$Opens$Modifier;") => Self::ModifierValues(ModifierClass::Opens, false),
        (Class::ModuleModifier(ModifierClass::Opens), "valueOf", "(Ljava/lang/String;)Ljava/lang/module/ModuleDescriptor$Opens$Modifier;") => Self::ModifierValues(ModifierClass::Opens, true),
        (Class::ModuleDirective(Requires), "compareTo", "(Ljava/lang/module/ModuleDescriptor$Requires;)I") => Self::Compare,
        (Class::ModuleDirective(Exports), "compareTo", "(Ljava/lang/module/ModuleDescriptor$Exports;)I") => Self::Compare,
        (Class::ModuleDirective(Opens), "compareTo", "(Ljava/lang/module/ModuleDescriptor$Opens;)I") => Self::Compare,
        (Class::ModuleDirective(Provides), "compareTo", "(Ljava/lang/module/ModuleDescriptor$Provides;)I") => Self::Compare,
        (Class::ModuleDirective(_), "compareTo", "(Ljava/lang/Object;)I") => Self::CompareBridge,
        (Class::ModuleDirective(_), "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Class::ModuleDirective(_), "hashCode", "()I") => Self::Hash,
    }

    pub fn flags(self) -> u16 {
        match self {
            Self::Builder(op) => op.flags(),
            Self::ModifierValues(..) => STATIC,
            Self::CompareBridge => BRIDGE | SYNTHETIC,
            _ => 0,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if let Self::ModifierValues(kind, by_name) = self {
            let class = Builtin::Language(Class::ModuleModifier(kind));
            if by_name {
                enums::value_of(class, linker, code);
            } else {
                enums::values(class, linker, code)?;
            }
            return Ok(Vec::new());
        }
        nonnull(0, linker, code);
        match self {
            Self::Name => field(class, NAME, 0, code),
            Self::RawVersion => {
                field(class, VERSION, 0, code);
                code.push(W::Call(factory(
                    Builtin::Http(http::Class::Optional),
                    "ofNullable",
                    "(Ljava/lang/Object;)Ljava/util/Optional;",
                    linker,
                )?));
            }
            Self::Version => return super::version::optional(class, VERSION, linker, code),
            Self::Qualified => {
                members_array(class, linker, code)?;
                code.extend([W::ArrayLen, W::I32Eqz, W::I32Eqz]);
            }
            Self::Members { list } => {
                return cached(class, MEMBERS_VIEW, code, |code| {
                    members_array(class, linker, code)?;
                    if list {
                        let as_list = factory(
                            Builtin::Streams(streams::Class::Arrays),
                            "asList",
                            "([Ljava/lang/Object;)Ljava/util/List;",
                            linker,
                        )?;
                        let immutable = factory(
                            Builtin::Collections(collections::Class::Collections),
                            "unmodifiableList",
                            "(Ljava/util/List;)Ljava/util/List;",
                            linker,
                        )?;
                        code.extend([W::Call(as_list), W::Call(immutable)]);
                    } else {
                        code.push(W::Call(set_factory(linker)?));
                    }
                    Ok(())
                });
            }
            Self::Modifiers(kind) => modifiers(class, FLAGS, kind, linker, code)?,
            Self::AccessFlags(location) => {
                return super::super::access_flags::from_field(
                    class, FLAGS, location, None, linker, code,
                );
            }
            Self::Compare | Self::CompareBridge | Self::Equals => {
                let equals = matches!(self, Self::Equals);
                super::version::check_other(class, equals, linker, code);
                let locals = compare(class, linker, code)?;
                if equals {
                    code.push(W::I32Eqz);
                }
                return Ok(locals);
            }
            Self::Hash => hash_directive(class, linker, code)?,
            Self::Text(short) => return text::emit(class, short, linker, code),
            Self::DescriptorValue(equals) => return descriptor_value(class, equals, linker, code),
            Self::Builder(op) => return op.emit(class, linker, code),
            Self::ModifierValues(..) => unreachable!(),
        }
        Ok(Vec::new())
    }
}

fn compare<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const DIFFERENCE: u32 = 2;
    const LEFT: u32 = 3;
    const RIGHT: u32 = 4;
    const LEFT_LENGTH: u32 = 5;
    const RIGHT_LENGTH: u32 = 6;
    const INDEX: u32 = 7;
    let string_compare = virtual_call(
        Builtin::String,
        "compareTo",
        "(Ljava/lang/String;)I",
        linker,
    )?;
    let branch_on_difference = |code: &mut Vec<W<'static>>, depth| {
        code.extend([
            W::LocalTee(DIFFERENCE),
            W::If(BlockType::Empty),
            W::LocalGet(DIFFERENCE),
            W::Br(depth),
            W::End,
        ]);
    };
    code.push(W::Block(BlockType::Result(ValType::I32)));
    field(class, NAME, 0, code);
    field(class, NAME, 1, code);
    code.push(W::Call(string_compare));
    branch_on_difference(code, 1);
    field(class, FLAGS, 0, code);
    field(class, FLAGS, 1, code);
    code.push(W::I32Sub);
    branch_on_difference(code, 1);
    if linker.classes.builtin(class) == Some(Builtin::Language(Class::ModuleDirective(Requires))) {
        super::version::compare(class, VERSION, LEFT, linker, code)?;
        code.push(W::End);
        return Ok(vec![ValType::I32, PAYLOAD]);
    }
    let array = reference_array(linker)?;
    for (receiver, local, length) in [(0, LEFT, LEFT_LENGTH), (1, RIGHT, RIGHT_LENGTH)] {
        field(class, MEMBERS, receiver, code);
        code.extend([
            W::LocalTee(local),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::ArrayLen,
            W::LocalSet(length),
        ]);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LEFT_LENGTH),
        W::I32GeU,
        W::LocalGet(INDEX),
        W::LocalGet(RIGHT_LENGTH),
        W::I32GeU,
        W::I32Or,
        W::BrIf(1),
    ]);
    for local in [LEFT, RIGHT] {
        code.extend([
            W::LocalGet(local),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::LocalGet(INDEX),
            W::ArrayGet(array),
        ]);
    }
    code.push(W::Call(string_compare));
    branch_on_difference(code, 3);
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(LEFT_LENGTH),
        W::LocalGet(RIGHT_LENGTH),
        W::I32Sub,
        W::End,
    ]);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn reference_array<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    linker.classes.load("[Ljava/lang/Object;")?;
    Ok(linker.classes.reference_array().expect("Object array"))
}

fn members_array<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, MEMBERS, 0, code);
    code.push(W::RefCastNonNull(HeapType::Concrete(reference_array(
        linker,
    )?)));
    Ok(())
}

fn set_factory<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    factory(
        Builtin::Collections(collections::Class::Set),
        "of",
        "([Ljava/lang/Object;)Ljava/util/Set;",
        linker,
    )
}

pub(super) fn modifiers<R: Read + Seek>(
    class: u32,
    slot: u32,
    kind: ModifierClass,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let builtin = Builtin::Language(Class::ModuleModifier(kind));
    let enum_class = linker.classes.load_builtin(builtin);
    let masks = kind.masks();
    let applicable = masks.iter().fold(0, |all, bit| all | bit);
    code.push(W::Call(linker.initialize(enum_class)));
    for subset in 1..(1 << masks.len()) {
        let selected: Vec<_> = masks
            .iter()
            .zip(kind.names())
            .enumerate()
            .filter_map(|(index, (&mask, &name))| {
                ((subset & (1 << index)) != 0).then_some((mask, name))
            })
            .collect();
        let bits = selected.iter().fold(0, |all, (bit, _)| all | bit);
        field(class, slot, 0, code);
        code.extend([
            W::I32Const(i32::from(applicable)),
            W::I32And,
            W::I32Const(i32::from(bits)),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let elements = selected
            .into_iter()
            .map(|(_, name)| W::GlobalGet(linker.object_constant(builtin, name).index))
            .collect::<Vec<_>>();
        set_of(elements.into_iter(), linker, code)?;
        code.extend([W::Return, W::End]);
    }
    set_of(std::iter::empty(), linker, code)
}

pub(super) fn read_set<R: Read + Seek>(
    class: u32,
    kind: DirectiveKind,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let instance = linker.builtin_instance(Builtin::Language(Class::ModuleDirective(kind)));
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let array = reference_array(linker)?;
    let set = set_factory(linker)?;
    code.push(W::Block(BlockType::Result(PAYLOAD)));
    field(class, PARSED, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    field(class, PARSED, 0, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(kind as i32),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::StructNewDefault(string),
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::StructNewDefault(instance),
        W::Call(linker.import(Import::ModuleDescriptorDirectives)),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::Call(set),
        W::Br(1),
        W::End,
    ]);
    let modules: Vec<_> = linker.classes.module_names().map(str::to_owned).collect();
    for name in modules {
        let entries = linker
            .classes
            .module_descriptor(&name)
            .expect("resolved module")
            .directives(kind);
        if entries.is_empty() {
            continue;
        }
        field(class, ID, 0, code);
        code.extend([
            W::I32Const(linker.classes.module_id(&name)),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let count = u32::try_from(entries.len())?;
        for entry in entries {
            emit_directive(entry, instance, array, linker, code)?;
        }
        code.extend([
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: count,
            },
            W::Call(set),
            W::Br(1),
            W::End,
        ]);
    }
    set_of(std::iter::empty(), linker, code)?;
    code.push(W::End);
    Ok(())
}

fn emit_directive<R: Read + Seek>(
    entry: Directive,
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::Call(concat::word(&entry.name, linker)),
        W::I32Const(i32::from(entry.flags)),
        entry
            .version
            .as_deref()
            .map_or(W::RefNull(NULL_REF), |text| {
                W::Call(concat::word(text, linker))
            }),
    ]);
    for member in &entry.members {
        code.push(W::Call(concat::word(member, linker)));
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: u32::try_from(entry.members.len())?,
        },
        W::RefNull(NULL_REF),
        W::StructNew(class),
    ]);
    Ok(())
}

// Hash modifier names, not enum identities, so a descriptor has a stable
// hash even when the declaring class is loaded by another runtime.
fn mods_hash(kind: ModifierClass, class: u32, slot: u32, c: &mut Vec<W<'static>>) {
    c.push(W::I32Const(0));
    for (name, mask) in kind.names().iter().zip(kind.masks()) {
        let hash = name
            .encode_utf16()
            .fold(0i32, |h, ch| h.wrapping_mul(31).wrapping_add(i32::from(ch)));
        field(class, slot, 0, c);
        c.extend([
            W::I32Const(i32::from(*mask)),
            W::I32And,
            W::I32Eqz,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
            W::I32Const(hash),
            W::End,
            W::I32Add,
        ]);
    }
}
fn mix(c: &mut Vec<W<'static>>) {
    c.extend([W::I32Const(43), W::I32Mul]);
}
fn hash_directive<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let Some(Builtin::Language(Class::ModuleDirective(kind))) = l.classes.builtin(class) else {
        unreachable!()
    };
    let str_hash = virtual_call(Builtin::String, "hashCode", "()I", l)?;
    if matches!(kind, Exports | Opens) {
        mods_hash(
            if kind == Exports {
                ModifierClass::Exports
            } else {
                ModifierClass::Opens
            },
            class,
            FLAGS,
            c,
        );
        mix(c);
    }
    field(class, NAME, 0, c);
    c.push(W::Call(str_hash));
    if matches!(kind, Exports | Opens) {
        c.push(W::I32Add);
    }
    mix(c);
    if kind == Requires {
        mods_hash(ModifierClass::Requires, class, FLAGS, c);
        c.push(W::I32Add);
        field(class, VERSION, 0, c);
        c.extend([
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
            W::I32Const(43),
            W::End,
            W::I32Mul,
        ]);
        field(class, VERSION, 0, c);
        c.extend([
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
        ]);
        field(class, VERSION, 0, c);
        super::version::hash(l, c)?;
        c.extend([W::End, W::I32Add]);
    } else {
        let (name, desc) = if kind == Provides {
            ("providers", "()Ljava/util/List;")
        } else {
            ("targets", "()Ljava/util/Set;")
        };
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Language(Class::ModuleDirective(kind)),
                name,
                desc,
                l,
            )?),
            W::Call(virtual_call(
                Builtin::Collections(collections::Class::Collection),
                "hashCode",
                "()I",
                l,
            )?),
            W::I32Add,
        ]);
    }
    Ok(())
}

fn descriptor_value<R: Read + Seek>(
    class: u32,
    equals: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let descriptor = Builtin::Language(Class::ModuleDescriptor);
    let set = Builtin::Collections(collections::Class::Set);
    let optional = Builtin::Http(http::Class::Optional);
    if equals {
        super::version::check_other(class, true, l, c);
        for local in 0..2 {
            field(class, super::FLAGS, local, c);
        }
        c.push(W::I32Eq);
    }
    for (name, owner, signature) in [
        ("name", Builtin::String, "()Ljava/lang/String;"),
        ("requires", set, "()Ljava/util/Set;"),
        ("packages", set, "()Ljava/util/Set;"),
        ("exports", set, "()Ljava/util/Set;"),
        ("opens", set, "()Ljava/util/Set;"),
        ("uses", set, "()Ljava/util/Set;"),
        ("provides", set, "()Ljava/util/Set;"),
        ("version", optional, "()Ljava/util/Optional;"),
        ("rawVersion", optional, "()Ljava/util/Optional;"),
        ("mainClass", optional, "()Ljava/util/Optional;"),
    ] {
        let get = virtual_call(descriptor, name, signature, l)?;
        if equals {
            c.extend([
                W::LocalGet(0),
                W::Call(get),
                W::LocalGet(1),
                W::Call(get),
                W::Call(virtual_call(owner, "equals", "(Ljava/lang/Object;)Z", l)?),
                W::I32And,
            ]);
        } else {
            if name != "name" {
                mix(c);
            }
            if name == "rawVersion" {
                // A parsed version occupies the version slot and has no separate raw hash.
                let ver = virtual_call(descriptor, "version", "()Ljava/util/Optional;", l)?;
                c.extend([
                    W::LocalGet(0),
                    W::Call(ver),
                    W::Call(virtual_call(optional, "isPresent", "()Z", l)?),
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                ]);
            }
            c.extend([
                W::LocalGet(0),
                W::Call(get),
                W::Call(virtual_call(owner, "hashCode", "()I", l)?),
            ]);
            if name == "rawVersion" {
                c.push(W::End);
            }
            if name == "name" {
                mix(c);
                mods_hash(ModifierClass::Module, class, super::FLAGS, c);
            }
            c.push(W::I32Add);
        }
    }
    if equals {
        return Ok(vec![]);
    }
    c.extend([
        W::LocalTee(1),
        W::I32Eqz,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(-1),
        W::Else,
        W::LocalGet(1),
        W::End,
    ]);
    Ok(vec![ValType::I32])
}

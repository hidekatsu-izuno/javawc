//! Module attribute factories and the mutable callback-scoped builder.
use super::*;
use crate::java::classfile::VARARGS;
use crate::wasm::bytecode::{documents::throw, memberentry, sam};

#[derive(Clone, Copy, PartialEq)]
enum Symbol {
    Class,
    Module,
    Package,
}

const SET_TYPE: Builtin = Builtin::Collections(Collection::LinkedHashSet);
const COLLECTION: Builtin = Builtin::Collections(Collection::Collection);
const MODULE_FACTORY: &str = "(Ljava/lang/classfile/constantpool/ModuleEntry;ILjava/lang/classfile/constantpool/Utf8Entry;Ljava/util/Collection;Ljava/util/Collection;Ljava/util/Collection;Ljava/util/Collection;Ljava/util/Collection;)Ljava/lang/classfile/attribute/ModuleAttribute;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum BuilderOp {
    Build(bool),
    HashInfo(bool),
    Name,
    Flags(bool),
    Version,
    Add(u32),
    UseSymbol,
    Directive(Class, &'static str),
    Factory {
        symbols: bool,
        flags: bool,
        array: bool,
    },
    Packages(bool),
    Equals,
    Hash,
}

impl BuilderOp {
    pub(in crate::wasm::bytecode::class_file) fn access(self) -> u16 {
        match self {
            Self::Build(_) | Self::HashInfo(_) => STATIC,
            Self::Factory { array, .. } | Self::Packages(array) => {
                STATIC | if array { VARARGS } else { 0 }
            }
            Self::Flags(true) => VARARGS,
            Self::Directive(_, desc) if desc.contains('[') => VARARGS,
            Self::Hash | Self::Equals => FINAL,
            _ => 0,
        }
    }
    pub(in crate::wasm::bytecode::class_file) fn emit<R: Read + Seek>(
        self,
        owner: Class,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let mut locals = vec![];
        match self {
            Self::HashInfo(symbol) => {
                nonnull(0, l, c);
                nonnull(1, l, c);
                if symbol {
                    named(0, Symbol::Module, l, c)?;
                } else {
                    c.push(LocalGet(0));
                }
                c.extend([
                    LocalGet(1),
                    StructNew(l.builtin_instance(ParsedModuleHash.builtin())),
                ]);
                return Ok(locals);
            }
            Self::Build(symbol) => {
                nonnull(0, l, c);
                nonnull(1, l, c);
                let ty = l.builtin_instance(ModuleBuilderImpl.builtin());
                let (set, init) = collections::constructor(id, SET_TYPE, "()V", l)?;
                if symbol {
                    named(0, Symbol::Module, l, c)?;
                } else {
                    c.push(LocalGet(0));
                }
                c.extend([I32Const(0), RefNull(NULL_REF)]);
                for _ in 3..8 {
                    c.extend([StructNewDefault(set), LocalTee(2), Call(init), LocalGet(2)]);
                }
                c.extend([
                    StructNew(ty),
                    LocalSet(2),
                    LocalGet(1),
                    LocalGet(2),
                    Call(virtual_call(
                        Builtin::Sam(sam::CONSUMER),
                        "accept",
                        "(Ljava/lang/Object;)V",
                        l,
                    )?),
                ]);
                for slot in 0..8 {
                    field(ty, slot, 2, c);
                }
                c.push(Call(static_call(
                    id,
                    AttributeType(Kind::Module).builtin(),
                    "of",
                    MODULE_FACTORY,
                    l,
                )?));
                return Ok(vec![PAYLOAD]);
            }
            Self::Name | Self::Flags(_) | Self::Version => {
                let ty = l.builtin_instance(ModuleBuilderImpl.builtin());
                c.extend([LocalGet(0), cast(ty)]);
                let slot = match self {
                    Self::Name => {
                        named(1, Symbol::Module, l, c)?;
                        0
                    }
                    Self::Flags(array) => {
                        if array {
                            locals = flag_mask(id, 1, 2, "MODULE", true, l, c)?;
                        } else {
                            c.push(LocalGet(1));
                        }
                        1
                    }
                    _ => {
                        optional_text(1, l, c);
                        2
                    }
                };
                c.push(StructSet {
                    struct_type_index: ty,
                    field_index: slot,
                });
            }
            Self::Add(_) | Self::UseSymbol | Self::Directive(..) => {
                let slot = match self {
                    Self::Add(slot) => slot,
                    Self::UseSymbol => 6,
                    Self::Directive(kind, _) => match kind {
                        ModuleRequireInfo => 3,
                        ModuleExportInfo => 4,
                        ModuleOpenInfo => 5,
                        ModuleProvideInfo => 7,
                        _ => unreachable!(),
                    },
                    _ => unreachable!(),
                };
                field(l.builtin_instance(ModuleBuilderImpl.builtin()), slot, 0, c);
                match self {
                    Self::Directive(kind, desc) => {
                        for i in 1..=if kind == ModuleProvideInfo { 2 } else { 3 } {
                            c.push(LocalGet(i));
                        }
                        c.push(Call(static_call(id, kind.builtin(), "of", desc, l)?));
                    }
                    Self::UseSymbol => memberentry::class_entry(1, l, c)?,
                    _ => {
                        nonnull(1, l, c);
                        c.push(LocalGet(1));
                    }
                }
                c.extend([
                    Call(virtual_call(SET_TYPE, "add", "(Ljava/lang/Object;)Z", l)?),
                    Drop,
                ]);
            }
            Self::Packages(array) => {
                let result = entries(0, 1, Symbol::Package, array, l, c)?;
                c.push(Call(static_call(
                    id,
                    owner.builtin(),
                    "of",
                    "(Ljava/util/List;)Ljava/lang/classfile/attribute/ModulePackagesAttribute;",
                    l,
                )?));
                return Ok(result);
            }
            Self::Factory {
                symbols,
                flags,
                array,
            } => {
                let (ty, desc) = match owner {
                    ModuleRequireInfo => (ParsedRequire, Symbol::Module),
                    ModuleExportInfo => (ParsedExport, Symbol::Package),
                    ModuleOpenInfo => (ParsedOpen, Symbol::Package),
                    ModuleProvideInfo => (ParsedProvide, Symbol::Class),
                    _ => unreachable!(),
                };
                nonnull(0, l, c);
                let last = if owner == ModuleProvideInfo { 1 } else { 2 };
                if last == 2 {
                    if flags {
                        locals = flag_mask(id, 1, 3, owner.flag_methods().1, false, l, c)?;
                    } else {
                        c.push(LocalGet(1));
                    }
                }
                if symbols {
                    named(0, desc, l, c)?;
                } else {
                    c.push(LocalGet(0));
                }
                if owner == ModuleRequireInfo {
                    if symbols {
                        optional_text(2, l, c);
                    } else {
                        c.push(LocalGet(2));
                    }
                    optional(id, l, c)?;
                } else if symbols {
                    let element = if owner == ModuleProvideInfo {
                        Symbol::Class
                    } else {
                        Symbol::Module
                    };
                    locals.extend(entries(
                        last,
                        last + 1 + locals.len() as u32,
                        element,
                        array,
                        l,
                        c,
                    )?);
                } else {
                    nonnull(last, l, c);
                    attributes::immutable_list(id, last, array, l, c)?;
                }
                c.push(StructNew(l.builtin_instance(ty.builtin())));
                return Ok(locals);
            }
            Self::Equals | Self::Hash => {
                value_method(owner, id, matches!(self, Self::Equals), l, c)?;
                return Ok(locals);
            }
        }
        c.push(LocalGet(0));
        Ok(locals)
    }
}

fn optional_text<R: Read + Seek>(slot: u32, l: &mut Linker<R>, c: &mut Code) {
    c.extend([
        LocalGet(slot),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        RefNull(NULL_REF),
        Else,
        LocalGet(slot),
    ]);
    c.extend(unbound_utf8(l));
    c.push(End);
}

fn named<R: Read + Seek>(slot: u32, desc: Symbol, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    if desc == Symbol::Class {
        return memberentry::class_entry(slot, l, c);
    }
    nonnull(slot, l, c);
    let (getter, ty) = if desc == Symbol::Package {
        ("internalName", Pool::ParsedPackageEntry)
    } else {
        ("name", Pool::ParsedModuleEntry)
    };
    let interface = if desc == Symbol::Package {
        Pool::PackageDesc
    } else {
        Pool::ModuleDesc
    };
    c.extend([
        LocalGet(slot),
        Call(virtual_call(
            Builtin::MemberEntry(interface),
            getter,
            TEXT,
            l,
        )?),
    ]);
    c.extend(unbound_utf8(l));
    c.extend(memberentry::detached(ty, l));
    Ok(())
}

fn array_input<R: Read + Seek>(
    slot: u32,
    array: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<u32> {
    nonnull(slot, l, c);
    if !array {
        c.extend([
            LocalGet(slot),
            Call(virtual_call(
                COLLECTION,
                "toArray",
                "()[Ljava/lang/Object;",
                l,
            )?),
            LocalSet(slot),
        ]);
    }
    // Typed varargs arrays and Object[] are sibling WasmGC array types.
    l.classes.load("[Ljava/lang/Object;")?;
    Ok(l.classes
        .reference_array()
        .expect("reference array storage"))
}

fn entries<R: Read + Seek>(
    slot: u32,
    base: u32,
    desc: Symbol,
    array: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let input = array_input(slot, array, l, c)?;
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    let (out, index, temp) = (base, base + 1, base + 2);
    collections::snapshot_list(l, c, |l, c| {
        c.extend([
            LocalGet(slot),
            cast(input),
            ArrayLen,
            ArrayNewDefault(objects),
            LocalSet(out),
            Block(BlockType::Empty),
            Loop(BlockType::Empty),
            LocalGet(index),
            LocalGet(slot),
            cast(input),
            ArrayLen,
            I32GeU,
            BrIf(1),
            LocalGet(out),
            cast(objects),
            LocalGet(index),
            LocalGet(slot),
            cast(input),
            LocalGet(index),
            ArrayGet(input),
            LocalSet(temp),
        ]);
        named(temp, desc, l, c)?;
        c.extend([
            ArraySet(objects),
            LocalGet(index),
            I32Const(1),
            I32Add,
            LocalSet(index),
            Br(0),
            End,
            End,
            LocalGet(out),
            cast(objects),
        ]);
        Ok(())
    })?;
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

pub(in crate::wasm::bytecode::class_file) fn flag_mask<R: Read + Seek>(
    id: u32,
    slot: u32,
    base: u32,
    location: &'static str,
    array: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let objects = array_input(slot, array, l, c)?;
    let (mask, index, item) = (base, base + 1, base + 2);
    let flag = access_flag(access_flags::Class::Flag);
    c.extend([
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
        LocalGet(index),
        LocalGet(slot),
        cast(objects),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(slot),
        cast(objects),
        LocalGet(index),
        ArrayGet(objects),
        LocalSet(item),
    ]);
    nonnull(item, l, c);
    c.extend([
        LocalGet(item),
        Call(virtual_call(flag, "locations", SET, l)?),
    ]);
    elements::flag_location(location, id, l, c)?;
    c.extend([
        Call(virtual_call(
            Builtin::Collections(Collection::Set),
            "contains",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        I32Eqz,
        If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([
        End,
        LocalGet(mask),
        LocalGet(item),
        Call(virtual_call(flag, "mask", "()I", l)?),
        I32Or,
        LocalSet(mask),
        LocalGet(index),
        I32Const(1),
        I32Add,
        LocalSet(index),
        Br(0),
        End,
        End,
        LocalGet(mask),
    ]);
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}

// LinkedHashSet compares directives by value, including their ordered targets.
fn value_method<R: Read + Seek>(
    owner: Class,
    id: u32,
    equals: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    if equals {
        c.push(LocalGet(1));
        l.type_test(id, c);
        c.extend([
            I32Eqz,
            If(BlockType::Empty),
            I32Const(0),
            Return,
            End,
            I32Const(1),
        ]);
    } else {
        c.push(I32Const(0));
    }
    let slots: &[u32] = match owner {
        ParsedModuleHash | ParsedProvide => &[0, 1],
        _ => &[1, 0, 2],
    };
    for &slot in slots {
        let integer = slot == 0 && matches!(owner, ParsedRequire | ParsedExport | ParsedOpen);
        if equals {
            field(id, slot, 0, c);
            field(id, slot, 1, c);
            if integer {
                c.push(I32Eq);
            } else {
                c.push(Call(virtual_call(
                    Builtin::Object,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?));
            }
            c.push(I32And);
        } else {
            c.extend([I32Const(31), I32Mul]);
            field(id, slot, 0, c);
            if !integer {
                c.push(Call(virtual_call(Builtin::Object, "hashCode", "()I", l)?));
            }
            c.push(I32Add);
        }
    }
    Ok(())
}

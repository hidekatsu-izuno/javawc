//! Constant-pool member references. The owner is a ClassEntry and the
//! name/descriptor pair retains its Utf8Entry identity across all views.
mod api;
mod arguments;
mod descriptors;
mod dynamic;
mod handles;
mod pool_builder;
mod pool_entries;
mod signatures;
use super::{
    Body, class_file, concat, crypto,
    documents::{field, nonnull, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
};
use crate::wasm::bytecode::NIL;
use Class::*;
use anyhow::Result;
pub(super) use api::Class;
pub(super) use handles::METHOD_FACTORY;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const INT: ValType = ValType::I32;
const TEXT: &str = "()Ljava/lang/String;";
const UTF: &str = "()Ljava/lang/classfile/constantpool/Utf8Entry;";
const NAT: &str = "()Ljava/lang/classfile/constantpool/NameAndTypeEntry;";
const CLASS: Builtin = Builtin::ClassFileApi(class_file::Class::ClassDesc);
const METHOD: Builtin = Builtin::ClassFileApi(class_file::Class::MethodTypeDesc);
const STRING: Builtin = Builtin::String;
const BAD: Builtin = Builtin::IllegalArgumentException;
fn contract(name: &str) -> Builtin {
    Builtin::by_name(name).expect("class-file dependency")
}
impl Class {
    pub(super) fn since(self) -> u16 {
        if matches!(
            self,
            ModuleDesc | PackageDesc | ModuleDescImpl | PackageDescImpl
        ) {
            21
        } else if self == HandleSymbol || self.name().starts_with("java/lang/constant/") {
            17
        } else {
            24
        }
    }
    pub(super) fn parent(self) -> Builtin {
        if matches!(self, AsTypeSymbol | DynamicConstantSymbol) {
            return Builtin::ClassFileApi(class_file::Class::DynamicConstantDesc);
        }
        if self == ConstantPoolException {
            return Builtin::IllegalArgumentException;
        }
        Builtin::Object
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            ParsedFieldRefEntry
            | ParsedMethodRefEntry
            | ParsedInterfaceMethodRefEntry
            | ParsedNameAndTypeEntry
            | ParsedBootstrapMethodEntry => &[PAYLOAD, PAYLOAD, PAYLOAD, INT],
            ParsedInvokeDynamicEntry | ParsedConstantDynamicEntry => {
                &[PAYLOAD, PAYLOAD, PAYLOAD, INT, INT]
            }
            ParsedMethodHandleEntry => &[INT, PAYLOAD, PAYLOAD, INT],
            PoolUtf8Entry
            | PoolClassEntry
            | PoolStringEntry
            | ParsedMethodTypeEntry
            | ParsedModuleEntry
            | ParsedPackageEntry => &[PAYLOAD, PAYLOAD, INT],
            PoolIntegerEntry => &[INT, PAYLOAD, INT],
            PoolFloatEntry => &[ValType::F32, PAYLOAD, INT],
            PoolLongEntry => &[ValType::I64, PAYLOAD, INT],
            PoolDoubleEntry => &[ValType::F64, PAYLOAD, INT],
            PoolIterator => &[PAYLOAD, INT],
            PoolBuilder => &[PAYLOAD; 5],
            ModuleDescImpl | PackageDescImpl => &[PAYLOAD],
            ParsedBaseTypeSig | ParsedClassTypeSig | ParsedTypeVarSig | ParsedArrayTypeSig => {
                &[PAYLOAD]
            }
            DynamicCallSiteDesc => &[PAYLOAD; 4],
            HandleSymbol => &[PAYLOAD; 5],
            BoundArg => &[PAYLOAD, PAYLOAD],
            _ => &[],
        }
    }
    fn ty<R: Read + Seek>(self, l: &mut Linker<R>) -> u32 {
        l.builtin_instance(Builtin::MemberEntry(self))
    }
}
#[derive(Clone, Copy)]
pub(super) struct Method {
    owner: Class,
    name: &'static str,
    desc: &'static str,
    flags: u16,
}
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        api::entries(owner).iter().map(|&(n, d, _)| (n, d))
    }
    pub(super) fn find(owner: Class, n: &str, d: &str) -> Option<Self> {
        api::entries(owner)
            .iter()
            .find(|&&(a, b, _)| (a, b) == (n, d))
            .map(|&(name, desc, flags)| Self {
                owner,
                name,
                desc,
                flags,
            })
    }
    pub(super) fn since(self) -> u16 {
        self.owner.since()
    }
    pub(super) fn access(self) -> u16 {
        self.flags
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let locals = if self.flags & 1024 != 0 {
            c.push(W::Unreachable);
            vec![]
        } else if matches!(self.owner, MethodHandleDesc | HandleSymbol | AsTypeSymbol) {
            handles::emit(self, class,l,c)?
        } else if self.owner == DynamicCallSiteDesc {
            dynamic::emit(self, class, l, c)?
        } else if matches!(
            self.owner,
            ModuleDesc | PackageDesc | ModuleDescImpl | PackageDescImpl | DynamicConstantSymbol
        ) {
            descriptors::emit(self, class, l, c)?
        } else if matches!(self.owner, ConstantPoolBuilder | PoolBuilder) {
            pool_builder::emit(self, class, l, c)?
        } else if matches!(
            self.owner,
            ConstantPoolException
                | ConstantPool
                | PoolIterator
                | MethodTypeEntry
                | ConstantDynamicEntry
                | PoolUtf8Entry
                | PoolClassEntry
                | PoolIntegerEntry
                | PoolFloatEntry
                | PoolLongEntry
                | PoolDoubleEntry
                | PoolStringEntry
                | ParsedMethodTypeEntry
                | ParsedModuleEntry
                | ParsedPackageEntry
                | ParsedMethodHandleEntry
                | ParsedBootstrapMethodEntry
                | ParsedConstantDynamicEntry
                | ParsedFieldRefEntry
                | ParsedMethodRefEntry
                | ParsedInterfaceMethodRefEntry
                | ParsedNameAndTypeEntry
                | ParsedInvokeDynamicEntry
        ) || (self.owner == InvokeDynamicEntry && self.name == "asSymbol")
        {
            pool_entries::emit(self, class, l, c)?
        } else if matches!(self.owner, TypeArg | BoundArg)
            || matches!(
                self.name,
                "typeArgs" | "className" | "outerType" | "classDesc"
            )
        {
            arguments::emit(self, class, l, c)?
        } else if self.owner.name().contains("Sig") {
            signatures::emit(self, class, l, c)?
        } else {
            match self.name {
                "name" | "type" => c.extend([
                    W::LocalGet(0),
                    call(Builtin::MemberEntry(self.owner), "nameAndType", NAT, l)?,
                    call(Builtin::MemberEntry(NameAndTypeEntry), self.name, UTF, l)?,
                ]),
                "typeSymbol" => {
                    let field = self.owner == FieldRefEntry;
                    let source = if self.owner == InvokeDynamicEntry {
                        DynamicConstantPoolEntry
                    } else {
                        MemberRefEntry
                    };
                    c.extend([
                        W::LocalGet(0),
                        call(Builtin::MemberEntry(source), "type", UTF, l)?,
                        call(
                            Builtin::ClassFileApi(class_file::Class::Utf8Entry),
                            "stringValue",
                            TEXT,
                            l,
                        )?,
                        W::Call(static_call(
                            class,
                            if field { CLASS } else { METHOD },
                            "ofDescriptor",
                            if field {
                                "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;"
                            } else {
                                "(Ljava/lang/String;)Ljava/lang/constant/MethodTypeDesc;"
                            },
                            l,
                        )?),
                    ])
                }
                "constantValue" => c.extend([
                    W::LocalGet(0),
                    call(
                        Builtin::MemberEntry(MethodHandleEntry),
                        "asSymbol",
                        "()Ljava/lang/constant/DirectMethodHandleDesc;",
                        l,
                    )?,
                ]),
                _ => unreachable!(),
            }
            vec![]
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn call<R: Read + Seek>(owner: Builtin, n: &str, d: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(owner, n, d, l)?))
}
pub(super) fn class_entry<R: Read + Seek>(
    source: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(source, l, c);
    let desc = call(CLASS, "descriptorString", TEXT, l)?;
    c.extend([
        W::LocalGet(source),
        call(CLASS, "isPrimitive", "()Z", l)?,
        W::If(BlockType::Empty),
    ]);
    throw(BAD, l, c);
    c.extend([
        W::End,
        W::LocalGet(source),
        call(CLASS, "isArray", "()Z", l)?,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(source),
        desc.clone(),
        W::Else,
        W::LocalGet(source),
        desc.clone(),
        W::I32Const(1),
        W::LocalGet(source),
        desc,
        call(STRING, "length", "()I", l)?,
        W::I32Const(1),
        W::I32Sub,
        call(STRING, "substring", "(II)Ljava/lang/String;", l)?,
        W::End,
        W::StructNew(l.builtin_instance(Builtin::ClassFileApi(class_file::Class::ParsedUtf8))),
        W::StructNew(
            l.builtin_instance(Builtin::ClassFileApi(class_file::Class::ParsedClassEntry)),
        ),
    ]);
    Ok(())
}
pub(super) fn create_member<R: Read + Seek>(
    is_invoke: bool,
    owner: u32,
    name: u32,
    descriptor: u32,
    interface: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    member(
        is_invoke,
        owner,
        interface,
        |c, ty| {
            c.extend([
                W::LocalGet(name),
                W::LocalGet(descriptor),
                NIL,
                W::I32Const(0),
                W::StructNew(ty),
            ])
        },
        l,
        c,
    )
}
pub(super) fn create_member_nat<R: Read + Seek>(
    is_invoke: bool,
    owner: u32,
    nat: u32,
    interface: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    member(
        is_invoke,
        owner,
        interface,
        |c, _| c.push(W::LocalGet(nat)),
        l,
        c,
    )
}
fn member<R: Read + Seek>(
    invoke: bool,
    owner: u32,
    interface: Option<u32>,
    pair: impl Fn(&mut Vec<W<'static>>, u32),
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let nat = ParsedNameAndTypeEntry.ty(l);
    let mut emit = |kind: Class, c: &mut Vec<W<'static>>| {
        c.push(W::LocalGet(owner));
        pair(c, nat);
        c.extend([NIL, W::I32Const(0), W::StructNew(kind.ty(l))])
    };
    if invoke && let Some(flag) = interface {
        c.extend([W::LocalGet(flag), W::If(BlockType::Result(PAYLOAD))]);
        emit(ParsedInterfaceMethodRefEntry, c);
        c.push(W::Else);
        emit(ParsedMethodRefEntry, c);
        c.push(W::End)
    } else {
        emit(
            if invoke {
                ParsedMethodRefEntry
            } else {
                ParsedFieldRefEntry
            },
            c,
        )
    }
    Ok(())
}
pub(super) fn create_dynamic<R: Read + Seek>(
    name: u32,
    descriptor: u32,
    bootstrap_index: u32,
    index: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(name),
        W::LocalGet(descriptor),
        NIL,
        W::I32Const(0),
        W::StructNew(ParsedNameAndTypeEntry.ty(l)),
        NIL,
        NIL,
        W::LocalGet(bootstrap_index),
        W::LocalGet(index),
        W::StructNew(ParsedInvokeDynamicEntry.ty(l)),
    ]);
    Ok(())
}

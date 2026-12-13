//! Servlet security constraint value objects. Policy installation is separate.
use super::{
    Class::{HttpConstraintElement, HttpMethodConstraintElement},
    GET_STRING,
    emit::{cast, get, set},
    parameters::empty_array,
};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        annotation::{self, jakarta::Class as Jakarta},
        collections::Class as Collection,
        concat::word,
        documents::nonnull,
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const SEMANTIC: &str = "()Ljakarta/servlet/annotation/ServletSecurity$EmptyRoleSemantic;";
const TRANSPORT: &str = "()Ljakarta/servlet/annotation/ServletSecurity$TransportGuarantee;";
const ROLES: &str = "()[Ljava/lang/String;";
const FULL: &str = "(Ljakarta/servlet/annotation/ServletSecurity$EmptyRoleSemantic;Ljakarta/servlet/annotation/ServletSecurity$TransportGuarantee;[Ljava/lang/String;)V";
const METHODS: &str = "[Ljakarta/servlet/annotation/HttpMethodConstraint;";
const MAP: &str = "java/util/Map";
const INVALID: Builtin = Builtin::IllegalArgumentException;
// Subclasses share the three inherited fields. Their fourth field holds the
// method name or the map of method names to constraints, respectively.
const EXTRA: u32 = 3;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Default,
    Semantic,
    Transport,
    Full,
    Named(bool),
    Security(bool, bool),
    Annotation,
    Snapshot(bool),
}

fn reference(owner: &str, name: &str, descriptor: &str) -> MethodRef {
    MethodRef {
        class: owner.into(),
        name: name.into(),
        descriptor: descriptor.into(),
    }
}

fn call<R: Read + Seek>(
    owner: &str,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<W<'static>> {
    let class = linker.classes.load(owner)?;
    Ok(W::Call(
        linker
            .virtual_call(
                0,
                &reference(owner, name, descriptor),
                linker.classes.is_interface(class),
            )?
            .0,
    ))
}

fn init<R: Read + Seek>(
    owner: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<W<'static>> {
    let class = linker.classes.load(owner)?;
    Ok(W::Call(
        linker
            .construct(class, &reference(owner, "<init>", descriptor), class, class)?
            .expect("constraint constructor"),
    ))
}

fn constant<R: Read + Seek>(
    kind: Jakarta,
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let field = linker.object_constant(Builtin::Annotation(annotation::Class::Jakarta(kind)), name);
    code.extend([
        W::Call(linker.initialize(field.owner)),
        W::GlobalGet(field.index),
    ]);
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        temp: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Default | Self::Semantic | Self::Transport | Self::Full => {
                let array = linker.classes.load("[Ljava/lang/String;")?;
                if matches!(self, Self::Full) {
                    code.extend([
                        W::LocalGet(3),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(3),
                        cast(array),
                        W::ArrayLen,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                    ]);
                    constant(Jakarta::EmptyRoleSemantic, "DENY", linker, code);
                    code.extend([W::RefEq, W::If(BlockType::Empty)]);
                    exceptions::throw_new_with_message(
                        linker.exception(INVALID),
                        W::Call(word("Roles may not be specified when using DENY", linker)),
                        code,
                    );
                    code.extend([W::End, W::End, W::End]);
                }
                code.extend([W::LocalGet(0), cast(class)]);
                if matches!(self, Self::Semantic | Self::Full) {
                    code.push(W::LocalGet(1));
                } else {
                    constant(Jakarta::EmptyRoleSemantic, "PERMIT", linker, code);
                }
                code.extend([set(class, 0), W::LocalGet(0), cast(class)]);
                match self {
                    Self::Full => code.push(W::LocalGet(2)),
                    Self::Transport => code.push(W::LocalGet(1)),
                    _ => constant(Jakarta::TransportGuarantee, "NONE", linker, code),
                }
                code.extend([
                    set(class, 1),
                    W::LocalGet(0),
                    cast(class),
                    match self {
                        Self::Full => W::LocalGet(3),
                        Self::Transport => W::LocalGet(2),
                        _ => empty_array(array),
                    },
                    set(class, 2),
                ]);
            }
            Self::Named(copy) => {
                base(copy.then_some(2), linker, code)?;
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(1),
                    W::Else,
                ]);
                code.extend([
                    W::LocalGet(1),
                    call("java/lang/String", "isEmpty", "()Z", linker)?,
                    W::End,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    linker.exception(INVALID),
                    W::Call(word("Invalid HTTP method", linker)),
                    code,
                );
                code.extend([
                    W::End,
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    set(class, EXTRA),
                ]);
            }
            Self::Security(copy, methods) => {
                base(copy.then_some(1), linker, code)?;
                new_map(class, temp, linker, code)?;
                if !methods {
                    return Ok(vec![PAYLOAD]);
                }
                let source = if copy { 2 } else { 1 };
                let iter = temp + 1;
                code.extend([
                    W::LocalGet(source),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::LocalGet(source),
                    call(
                        "java/util/Collection",
                        "iterator",
                        "()Ljava/util/Iterator;",
                        linker,
                    )?,
                    W::LocalSet(iter),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(iter),
                    call("java/util/Iterator", "hasNext", "()Z", linker)?,
                    W::I32Eqz,
                    W::BrIf(1),
                    W::LocalGet(iter),
                    call("java/util/Iterator", "next", "()Ljava/lang/Object;", linker)?,
                    W::LocalSet(temp + 2),
                ]);
                insert(temp, temp + 2, temp + 3, linker, code)?;
                code.extend([W::Br(0), W::End, W::End]);
                return Ok(vec![PAYLOAD; 4]);
            }
            Self::Annotation => return annotation_constraints(class, temp, linker, code),
            Self::Snapshot(names) => {
                let set_class = linker.builtin_instance(Builtin::Collections(Collection::HashSet));
                code.extend([W::StructNewDefault(set_class), W::LocalTee(temp)]);
                code.extend(get(class, EXTRA, 0));
                code.push(if names {
                    call(MAP, "keySet", "()Ljava/util/Set;", linker)?
                } else {
                    call(MAP, "values", "()Ljava/util/Collection;", linker)?
                });
                code.extend([
                    init("java/util/HashSet", "(Ljava/util/Collection;)V", linker)?,
                    W::LocalGet(temp),
                ]);
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}

fn base<R: Read + Seek>(
    source: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::LocalGet(0));
    if let Some(local) = source {
        nonnull(local, linker, code);
        for (name, desc) in [
            ("getEmptyRoleSemantic", SEMANTIC),
            ("getTransportGuarantee", TRANSPORT),
            ("getRolesAllowed", ROLES),
        ] {
            code.extend([
                W::LocalGet(local),
                call(HttpConstraintElement.name(), name, desc, linker)?,
            ]);
        }
        code.push(init(HttpConstraintElement.name(), FULL, linker)?);
    } else {
        code.push(init(HttpConstraintElement.name(), "()V", linker)?);
    }
    Ok(())
}

fn new_map<R: Read + Seek>(
    class: u32,
    map: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let ty = linker.builtin_instance(Builtin::Collections(Collection::HashMap));
    code.extend([
        W::StructNewDefault(ty),
        W::LocalTee(map),
        init("java/util/HashMap", "()V", linker)?,
        W::LocalGet(0),
        cast(class),
        W::LocalGet(map),
        set(class, EXTRA),
    ]);
    Ok(())
}

fn insert<R: Read + Seek>(
    map: u32,
    method: u32,
    key: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(method, linker, code);
    code.extend([
        W::LocalGet(map),
        W::LocalGet(method),
        call(
            HttpMethodConstraintElement.name(),
            "getMethodName",
            GET_STRING,
            linker,
        )?,
        W::LocalTee(key),
        W::LocalGet(method),
        call(
            MAP,
            "putIfAbsent",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?,
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::Call(word("Duplicate method name: ", linker)),
        W::LocalGet(key),
        call(
            "java/lang/String",
            "concat",
            "(Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?,
        W::LocalSet(key),
    ]);
    exceptions::throw_new_with_message(linker.exception(INVALID), W::LocalGet(key), code);
    code.push(W::End);
    Ok(())
}

fn from_annotation<R: Read + Seek>(
    source: u32,
    kind: Jakarta,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let semantic = if kind == Jakarta::HttpConstraint {
        "value"
    } else {
        "emptyRoleSemantic"
    };
    for (name, desc) in [
        (semantic, SEMANTIC),
        ("transportGuarantee", TRANSPORT),
        ("rolesAllowed", ROLES),
    ] {
        code.extend([W::LocalGet(source), call(kind.name(), name, desc, linker)?]);
    }
    code.push(init(HttpConstraintElement.name(), FULL, linker)?);
    Ok(())
}

fn annotation_constraints<R: Read + Seek>(
    class: u32,
    map: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (source, array, method, index, constraint) = (map + 1, map + 2, map + 3, map + 4, map + 5);
    let security = Jakarta::ServletSecurity.name();
    let ty = linker.classes.load(METHODS)?;
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        call(
            security,
            "value",
            "()Ljakarta/servlet/annotation/HttpConstraint;",
            linker,
        )?,
        W::LocalSet(source),
        W::LocalGet(0),
    ]);
    from_annotation(source, Jakarta::HttpConstraint, linker, code)?;
    new_map(class, map, linker, code)?;
    code.extend([
        W::LocalGet(1),
        call(
            security,
            "httpMethodConstraints",
            &format!("(){METHODS}"),
            linker,
        )?,
        W::LocalSet(array),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(array),
        cast(ty),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(array),
        cast(ty),
        W::LocalGet(index),
        W::ArrayGet(ty),
        W::LocalSet(source),
        W::StructNewDefault(linker.builtin_instance(Builtin::Servlet(HttpMethodConstraintElement))),
        W::LocalTee(method),
        W::LocalGet(source),
        call(
            Jakarta::HttpMethodConstraint.name(),
            "value",
            GET_STRING,
            linker,
        )?,
        W::StructNewDefault(linker.builtin_instance(Builtin::Servlet(HttpConstraintElement))),
        W::LocalTee(constraint),
    ]);
    from_annotation(source, Jakarta::HttpMethodConstraint, linker, code)?;
    code.extend([
        W::LocalGet(constraint),
        init(
            HttpMethodConstraintElement.name(),
            "(Ljava/lang/String;Ljakarta/servlet/HttpConstraintElement;)V",
            linker,
        )?,
    ]);
    insert(map, method, source, linker, code)?;
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

// Keep the registration update atomic even if an overridden getter throws.
// All virtual calls run before the host receives any part of the policy.
pub(super) const ROWS_END: u32 = 6;
pub(super) fn security_rows<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const METHODS: u32 = 2;
    const ROWS: u32 = 3;
    const RULE: u32 = 4;
    const INDEX: u32 = 5;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    code.extend([
        W::LocalGet(1),
        call(
            super::Class::ServletSecurityElement.name(),
            "getHttpMethodConstraints",
            "()Ljava/util/Collection;",
            linker,
        )?,
        call(
            "java/util/Collection",
            "toArray",
            "()[Ljava/lang/Object;",
            linker,
        )?,
        W::LocalTee(METHODS),
        cast(array),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalSet(ROWS),
        W::Loop(BlockType::Empty),
        W::LocalGet(ROWS),
        cast(array),
        W::LocalGet(INDEX),
        W::LocalGet(INDEX),
        W::I32Eqz,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(1),
        W::LocalSet(RULE),
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::Else,
        W::LocalGet(METHODS),
        cast(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Sub,
        W::ArrayGet(array),
        W::LocalTee(RULE),
        call(
            HttpMethodConstraintElement.name(),
            "getMethodName",
            GET_STRING,
            linker,
        )?,
        W::End,
    ]);
    for (name, desc) in [
        ("getEmptyRoleSemantic", SEMANTIC),
        ("getTransportGuarantee", TRANSPORT),
    ] {
        code.extend([
            W::LocalGet(RULE),
            call(HttpConstraintElement.name(), name, desc, linker)?,
            call("java/lang/Enum", "name", GET_STRING, linker)?,
        ]);
    }
    code.extend([
        W::LocalGet(RULE),
        call(
            HttpConstraintElement.name(),
            "getRolesAllowed",
            ROLES,
            linker,
        )?,
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 4,
        },
        W::ArraySet(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(INDEX),
        W::LocalGet(ROWS),
        cast(array),
        W::ArrayLen,
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::LocalGet(ROWS),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

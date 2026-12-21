//! Guest-side ClassBuilder state and class-level element dispatch.
use super::*;
use crate::wasm::bytecode::{
    Code,
    documents::{self, throw},
    memberentry::Class as M,
    sam,
};
use W::*;
pub(super) mod body;
mod annotation_writer;
mod serialize;
pub(super) mod transform;
pub(super) mod writer;
const INT: ValType = ValType::I32;
const E: BlockType = BlockType::Empty;
const CPB: Builtin = Builtin::MemberEntry(M::ConstantPoolBuilder);
const CP: Builtin = Builtin::MemberEntry(M::ConstantPool);
const UTF_FACTORY: &str = "(Ljava/lang/String;)Ljava/lang/classfile/constantpool/Utf8Entry;";
const CLASS_UTF: &str =
    "(Ljava/lang/classfile/constantpool/Utf8Entry;)Ljava/lang/classfile/constantpool/ClassEntry;";
const CLASS_DESC: &str =
    "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/constantpool/ClassEntry;";
const BUILD: &str = "(Ljava/lang/classfile/constantpool/ClassEntry;Ljava/lang/classfile/constantpool/ConstantPoolBuilder;Ljava/util/function/Consumer;)[B";
const WITH: &str = "(Ljava/lang/classfile/ClassFileElement;)Ljava/lang/classfile/ClassFileBuilder;";
// Pool, major, minor, flags, superclass, interfaces, attributes, fields, methods, flags, this class and hierarchy option.
pub(super) const FIELDS: [ValType; 12] = [
    PAYLOAD, INT, INT, INT, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT, PAYLOAD, PAYLOAD,
];
// Member pool, name, descriptor, flags, attributes and owning class builder.
pub(super) const MEMBER_FIELDS: [ValType; 6] = [PAYLOAD, PAYLOAD, PAYLOAD, INT, PAYLOAD, PAYLOAD];
const FIELD_LIST: u32 = 7;
const METHOD_LIST: u32 = 8;

fn call<R: Read + Seek>(
    b: Builtin,
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(Call(virtual_call(b, name, desc, l)?))
}
fn put(id: u32, slot: u32) -> W<'static> {
    StructSet {
        struct_type_index: id,
        field_index: slot,
    }
}
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Module(bool),
    ModuleAccept,
    WriteTo(&'static str, &'static str),
    BuildDesc,
    Build,
    With(Class),
    Member(Class, bool, bool),
    MethodBody(bool),
    Accept(bool),
    Version,
    Flags(Class, bool),
    Super(bool),
    Interfaces(bool, bool),
}

impl Op {
    pub(super) fn access(self) -> u16 {
        use crate::java::classfile::{BRIDGE, SYNTHETIC, VARARGS};
        match self {
            Self::Flags(_, true) | Self::Interfaces(_, true) => VARARGS,
            Self::Accept(true) => SYNTHETIC | BRIDGE,
            _ => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let b = l.builtin_instance(DirectBuilder.builtin());
        match self {
            Self::WriteTo(name, desc) => {
                // Use the same Files.write implementation and access checks as Java callers.
                c.extend([LocalGet(1), LocalGet(0)]);
                c.extend((2..=1 + l.signature(desc)?.params.len() as u32).map(LocalGet));
                c.extend([
                    call(File.builtin(), name, desc, l)?,
                    I32Const(0),
                    ArrayNewDefault(l.classes.load("[Ljava/nio/file/OpenOption;")?),
                    Call(static_call(
                        id,
                        Builtin::by_name("java/nio/file/Files").unwrap(),
                        "write",
                        "(Ljava/nio/file/Path;[B[Ljava/nio/file/OpenOption;)Ljava/nio/file/Path;",
                        l,
                    )?),
                    Drop,
                ]);
                return Ok(vec![]);
            }
            Self::Module(handler) => {
                nonnull(1, l, c);
                if handler {
                    nonnull(2, l, c);
                }
                c.extend([
                    LocalGet(0),
                    Call(word("module-info", l)),
                    Call(static_call(
                        id,
                        ClassDesc.builtin(),
                        "of",
                        "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",
                        l,
                    )?),
                    LocalGet(1),
                    if handler {
                        LocalGet(2)
                    } else {
                        RefNull(NULL_REF)
                    },
                    StructNew(l.builtin_instance(ModuleConsumer.builtin())),
                    call(
                        File.builtin(),
                        "build",
                        "(Ljava/lang/constant/ClassDesc;Ljava/util/function/Consumer;)[B",
                        l,
                    )?,
                ]);
                return Ok(vec![]);
            }
            Self::ModuleAccept => {
                c.extend([
                    LocalGet(1),
                    I32Const(0x8000),
                    call(
                        ClassBuilder.builtin(),
                        "withFlags",
                        "(I)Ljava/lang/classfile/ClassBuilder;",
                        l,
                    )?,
                ]);
                field(id, 0, 0, c);
                c.extend([call(ClassFileBuilder.builtin(), "with", WITH, l)?, Drop]);
                field(id, 1, 0, c);
                c.extend([
                    LocalTee(2),
                    RefIsNull,
                    I32Eqz,
                    If(E),
                    LocalGet(2),
                    LocalGet(1),
                    call(
                        Builtin::Sam(sam::CONSUMER),
                        "accept",
                        "(Ljava/lang/Object;)V",
                        l,
                    )?,
                    End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::BuildDesc => {
                nonnull(1, l, c);
                c.extend([
                    Call(static_call(
                        id,
                        CPB,
                        "of",
                        "()Ljava/lang/classfile/constantpool/ConstantPoolBuilder;",
                        l,
                    )?),
                    LocalSet(3),
                    LocalGet(0),
                    LocalGet(3),
                    LocalGet(1),
                    call(CPB, "classEntry", CLASS_DESC, l)?,
                    LocalGet(3),
                    LocalGet(2),
                    call(File.builtin(), "build", BUILD, l)?,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Build => return serialize::build(id, l, c),
            Self::Accept(_) => {
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    call(ClassFileBuilder.builtin(), "with", WITH, l)?,
                    Drop,
                ]);
                return Ok(vec![]);
            }
            Self::Member(kind, symbol, handler) => {
                return member(kind, symbol, handler, false, id, l, c);
            }
            Self::MethodBody(symbol) => {
                return member(DirectMethodBuilder, symbol, true, true, id, l, c);
            }
            Self::With(owner) => {
                let b = l.builtin_instance(owner.builtin());
                nonnull(1, l, c);
                for (kind, slot, name, desc) in [
                    (ClassFileVersion, 1, "majorVersion", "()I"),
                    (AccessFlags, 3, "flagsMask", "()I"),
                    (Superclass, 4, "superclassEntry", ENTRY),
                    (Interfaces, 5, "interfaces", LIST),
                ] {
                    if !matches!(owner, DirectBuilder) && !matches!(kind, AccessFlags) {
                        continue;
                    }
                    let ty = l.classes.load_builtin(kind.builtin());
                    c.push(LocalGet(1));
                    l.type_test(ty, c);
                    c.extend([
                        If(E),
                        LocalGet(0),
                        cast(b),
                        LocalGet(1),
                        call(kind.builtin(), name, desc, l)?,
                    ]);
                    if matches!(owner, DirectMethodBuilder) {
                        check_static(b, 4, l, c);
                    }
                    c.push(put(b, slot));
                    if slot == 1 {
                        c.extend([
                            LocalGet(0),
                            cast(b),
                            LocalGet(1),
                            call(kind.builtin(), "minorVersion", "()I", l)?,
                            put(b, 2),
                        ]);
                    }
                    c.extend([LocalGet(0), Return, End]);
                }
                if owner == DirectBuilder {
                    transform::copy_member(l, c)?;
                }
                let attr = l.classes.load_builtin(Attribute.builtin());
                c.push(LocalGet(1));
                l.type_test(attr, c);
                c.push(If(E));
                let list = Builtin::Collections(Collection::List);
                field(b, if matches!(owner, DirectBuilder) { 6 } else { 4 }, 0, c);
                // A single-valued attribute replaces all earlier attributes
                // with the same mapper and moves to the end of the table.
                c.extend([
                    LocalSet(2),
                    LocalGet(1),
                    call(Attribute.builtin(), "attributeMapper", MAPPER, l)?,
                    LocalTee(3),
                    call(AttributeMapper.builtin(), "allowMultiple", "()Z", l)?,
                    I32Eqz,
                    If(E),
                    LocalGet(2),
                    call(list, "size", "()I", l)?,
                    LocalSet(4),
                    Block(E),
                    Loop(E),
                    LocalGet(4),
                    I32Eqz,
                    BrIf(1),
                    LocalGet(2),
                    LocalGet(4),
                    I32Const(1),
                    I32Sub,
                    LocalTee(4),
                    call(list, "get", "(I)Ljava/lang/Object;", l)?,
                    call(Attribute.builtin(), "attributeMapper", MAPPER, l)?,
                    LocalGet(3),
                    RefEq,
                    If(E),
                    LocalGet(2),
                    LocalGet(4),
                    call(list, "remove", "(I)Ljava/lang/Object;", l)?,
                    Drop,
                    End,
                    Br(0),
                    End,
                    End,
                    End,
                    LocalGet(2),
                    LocalGet(1),
                    call(list, "add", "(Ljava/lang/Object;)Z", l)?,
                    Drop,
                    Else,
                ]);
                throw(Builtin::UnsupportedOperationException, l, c);
                c.extend([End, LocalGet(0)]);
                return Ok(vec![PAYLOAD, PAYLOAD, INT]);
            }
            Self::Version => c.extend([
                LocalGet(0),
                cast(b),
                LocalGet(1),
                put(b, 1),
                LocalGet(0),
                cast(b),
                LocalGet(2),
                put(b, 2),
            ]),
            Self::Flags(owner, array) => {
                let b = l.builtin_instance(owner.builtin());
                let location = match owner {
                    DirectMethodBuilder => "METHOD",
                    DirectFieldBuilder => "FIELD",
                    _ => "CLASS",
                };
                c.extend([LocalGet(0), cast(b)]);
                let mut locals = if array {
                    modules::builder::flag_mask(id, 1, 2, location, true, l, c)?
                } else {
                    c.push(LocalGet(1));
                    vec![]
                };
                if matches!(owner, DirectMethodBuilder) {
                    check_static(b, 2 + locals.len() as u32, l, c);
                    locals.push(INT);
                }
                c.extend([put(b, 3), LocalGet(0)]);
                return Ok(locals);
            }
            Self::Super(symbol) => {
                nonnull(1, l, c);
                c.extend([LocalGet(0), cast(b)]);
                if symbol {
                    field(b, 0, 0, c);
                    c.extend([LocalGet(1), call(CPB, "classEntry", CLASS_DESC, l)?]);
                } else {
                    c.push(LocalGet(1));
                }
                c.push(put(b, 4));
            }
            Self::Interfaces(symbol, array) => {
                let desc = match (symbol, array) {
                    (_, false) => "(Ljava/util/List;)Ljava/lang/classfile/Interfaces;",
                    (false, true) => {
                        "([Ljava/lang/classfile/constantpool/ClassEntry;)Ljava/lang/classfile/Interfaces;"
                    }
                    (true, true) => {
                        "([Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/Interfaces;"
                    }
                };
                c.extend([
                    LocalGet(0),
                    cast(b),
                    LocalGet(1),
                    Call(static_call(
                        id,
                        Interfaces.builtin(),
                        if symbol { "ofSymbols" } else { "of" },
                        desc,
                        l,
                    )?),
                    call(Interfaces.builtin(), "interfaces", LIST, l)?,
                    put(b, 5),
                ]);
            }
        }
        c.push(LocalGet(0));
        Ok(vec![])
    }
}

// Method local slots depend on the initial ACC_STATIC bit.
fn check_static<R: Read + Seek>(b: u32, tmp: u32, l: &mut Linker<R>, c: &mut Code) {
    c.push(LocalTee(tmp));
    field(b, 3, 0, c);
    c.extend([I32Xor, I32Const(STATIC as i32), I32And, If(E)]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([End, LocalGet(tmp)]);
}

fn member<R: Read + Seek>(
    kind: Class,
    symbol: bool,
    handler: bool,
    with_code: bool,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let method = matches!(kind, DirectMethodBuilder);
    let class = l.builtin_instance(DirectBuilder.builtin());
    let ty = l.builtin_instance(kind.builtin());
    let callback = if method { 4 } else { 3 };
    let attrs = callback + 1;
    let member = attrs + 1;
    nonnull(1, l, c);
    nonnull(2, l, c);
    let chained = l.classes.builtin(id) == Some(ChainedClassBuilder.builtin());
    let pool = call(
        ClassFileBuilder.builtin(),
        "constantPool",
        "()Ljava/lang/classfile/constantpool/ConstantPoolBuilder;",
        l,
    )?;
    if symbol {
        for local in [1, 2] {
            c.extend([LocalGet(0), pool.clone()]);
            c.push(LocalGet(local));
            if local == 2 {
                let desc = if method { MethodTypeDesc } else { ClassDesc };
                c.push(call(desc.builtin(), "descriptorString", TEXT, l)?);
            }
            c.extend([call(CPB, "utf8Entry", UTF_FACTORY, l)?, LocalSet(local)]);
        }
    }
    let (array, ctor) =
        collections::constructor(id, Builtin::Collections(Collection::ArrayList), "()V", l)?;
    c.extend([StructNewDefault(array), LocalTee(attrs), Call(ctor)]);
    c.extend([LocalGet(0), pool.clone()]);
    c.extend([
        LocalGet(1),
        LocalGet(2),
        if method || !handler {
            LocalGet(3)
        } else {
            I32Const(0)
        },
        LocalGet(attrs),
        LocalGet(0),
    ]);
    if chained {
        // A method created by a transform inherits the terminal builder's context.
        let view = l.builtin_instance(ChainedClassBuilder.builtin());
        c.extend([LocalSet(member), Block(E), Loop(E), LocalGet(member),
            RefTestNonNull(HeapType::Concrete(view)), I32Eqz, BrIf(1)]);
        field(view, 0, member, c);
        c.extend([LocalSet(member), Br(0), End, End, LocalGet(member)]);
    }
    c.extend([
        StructNew(ty),
        LocalSet(member),
    ]);
    if with_code {
        c.extend([
            LocalGet(member),
            LocalGet(callback),
            call(
                MethodBuilder.builtin(),
                "withCode",
                "(Ljava/util/function/Consumer;)Ljava/lang/classfile/MethodBuilder;",
                l,
            )?,
            Drop,
        ]);
    } else if handler {
        nonnull(callback, l, c);
        c.extend([
            LocalGet(callback),
            LocalGet(member),
            call(
                Builtin::Sam(sam::CONSUMER),
                "accept",
                "(Ljava/lang/Object;)V",
                l,
            )?,
        ]);
    }
    // A chained builder must expose the completed member to downstream
    // transforms before the terminal builder publishes it.
    if chained {
        let model = if method {
            BufferedMethod
        } else {
            BufferedField
        };
        c.extend([LocalGet(0), LocalGet(1), LocalGet(2)]);
        field(ty, 3, member, c);
        c.extend([
            Call(word(if method { "METHOD" } else { "FIELD" }, l)),
            Call(static_call(
                id,
                access_flag(access_flags::Class::Location),
                "valueOf",
                "(Ljava/lang/String;)Ljava/lang/reflect/AccessFlag$Location;",
                l,
            )?),
            RefNull(NULL_REF),
            StructNew(l.builtin_instance(ParsedFlags.builtin())),
        ]);
        collections::snapshot_list(l, c, |l, c| {
            c.extend([
                LocalGet(attrs),
                call(
                    Builtin::Collections(Collection::List),
                    "toArray",
                    "()[Ljava/lang/Object;",
                    l,
                )?,
            ]);
            Ok(())
        })?;
        c.extend([
            StructNew(l.builtin_instance(model.builtin())),
            call(ClassFileBuilder.builtin(), "with", WITH, l)?,
        ]);
        return Ok(vec![PAYLOAD, PAYLOAD]);
    }
    // Publish only after a successful callback.
    field(class, if method { METHOD_LIST } else { FIELD_LIST }, 0, c);
    c.extend([
        LocalGet(member),
        call(
            Builtin::Collections(Collection::List),
            "add",
            "(Ljava/lang/Object;)Z",
            l,
        )?,
        Drop,
        LocalGet(0),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

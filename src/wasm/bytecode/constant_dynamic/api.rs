//! Direct calls to the same bootstraps used by CONSTANT_Dynamic. Arguments
//! here are runtime values, and the caller supplies its own lookup.
use super::*;
use crate::wasm::bytecode::{
    concat::word,
    documents::{nonnull, throw, virtual_call},
    instant::static_call,
    language::{lookup, method_handle, method_type, var_handle},
};

pub(in crate::wasm::bytecode) const NAME: &str = OWNER;
pub(in crate::wasm::bytecode) const BUILTIN: Builtin =
    Builtin::Language(language::Class::ConstantBootstraps);
const FACTORY: Builtin = Builtin::Language(language::Class::MethodHandles);
const BAD: Builtin = Builtin::IllegalArgumentException;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Null,
    PrimitiveClass,
    Enum,
    Final(bool),
    Invoke,
    Array,
    Field(bool),
    Cast,
}

impl Method {
    pub(in crate::wasm::bytecode) const METHODS: &[(&str, &str, Self)] = &[
        ("nullConstant", OBJECT_BOOTSTRAP, Self::Null),
        ("primitiveClass", CLASS_BOOTSTRAP, Self::PrimitiveClass),
        ("enumConstant", ENUM_BOOTSTRAP, Self::Enum),
        ("getStaticFinal", OBJECT_BOOTSTRAP, Self::Final(false)),
        (
            "getStaticFinal",
            DECLARED_FIELD_BOOTSTRAP,
            Self::Final(true),
        ),
        ("invoke", INVOKE_BOOTSTRAP, Self::Invoke),
        ("arrayVarHandle", VAR_ARRAY_BOOTSTRAP, Self::Array),
        ("fieldVarHandle", VAR_FIELD_BOOTSTRAP, Self::Field(false)),
        (
            "staticFieldVarHandle",
            VAR_FIELD_BOOTSTRAP,
            Self::Field(true),
        ),
        ("explicitCast", CAST_BOOTSTRAP, Self::Cast),
    ];

    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        caller: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Null => {
                nonnull(2, linker, code);
                code.extend([
                    W::LocalGet(2),
                    W::Call(virtual_call(Builtin::Class, "isPrimitive", "()Z", linker)?),
                    W::If(BlockType::Empty),
                    W::Call(word("not reference: ", linker)),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        Builtin::Class,
                        "getName",
                        "()Ljava/lang/String;",
                        linker,
                    )?),
                    W::Call(linker.concatenate_strings(2)),
                    W::LocalSet(0),
                ]);
                exceptions::throw_new_with_message(linker.exception(BAD), W::LocalGet(0), code);
                code.extend([W::End, W::RefNull(NULL_REF)]);
            }
            Self::PrimitiveClass => {
                nonnull(1, linker, code);
                nonnull(2, linker, code);
                expected(Builtin::Class, linker, code);
                code.push(W::Block(BlockType::Result(PAYLOAD)));
                let equal = linker.string_equals();
                for p in Primitive::VALUES.into_iter().chain([Primitive::Void]) {
                    code.extend([
                        W::LocalGet(1),
                        W::Call(word(p.descriptor(), linker)),
                        W::Call(equal),
                        W::If(BlockType::Empty),
                        W::Call(linker.primitive_mirror(p).1),
                        W::Br(1),
                        W::End,
                    ]);
                }
                let release = linker.classes.target_release();
                if release >= 21 {
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
                        W::I32Const(1),
                        W::I32Eq,
                    ]);
                    // Java 21 treats L as a known, non-primitive type code.
                    if release == 21 {
                        code.extend([
                            W::LocalGet(1),
                            W::Call(word("L", linker)),
                            W::Call(equal),
                            W::I32Eqz,
                            W::I32And,
                        ]);
                    }
                    let invalid = if release == 21 {
                        "not basic type char: "
                    } else {
                        "Bad method descriptor: "
                    };
                    code.extend([
                        W::If(BlockType::Result(PAYLOAD)),
                        W::Call(word(invalid, linker)),
                        W::Else,
                        W::Call(word("not primitive: ", linker)),
                        W::End,
                    ]);
                } else {
                    code.push(W::Call(word("not primitive: ", linker)));
                }
                code.extend([
                    W::LocalGet(1),
                    W::Call(linker.concatenate_strings(2)),
                    W::LocalSet(0),
                ]);
                exceptions::throw_new_with_message(linker.exception(BAD), W::LocalGet(0), code);
                code.push(W::End);
            }
            Self::Enum => {
                for i in 0..3 {
                    nonnull(i, linker, code);
                }
                access(2, linker, code)?;
                code.extend([
                    W::LocalGet(1),
                    W::Call(static_call(
                        caller,
                        Builtin::Enum,
                        "valueOf",
                        "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;",
                        linker,
                    )?),
                ]);
            }
            Self::Final(false) => {
                nonnull(2, linker, code);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Block(BlockType::Result(PAYLOAD)),
                ]);
                for p in Primitive::VALUES.into_iter().chain([Primitive::Void]) {
                    let class = linker.classes.load_builtin(Builtin::Wrapper(p));
                    code.extend([
                        W::LocalGet(2),
                        W::Call(linker.primitive_mirror(p).1),
                        W::RefEq,
                        W::If(BlockType::Empty),
                        W::Call(linker.class_mirror(class).1),
                        W::Br(1),
                        W::End,
                    ]);
                }
                code.extend([
                    W::LocalGet(2),
                    W::End,
                    W::Call(static_call(
                        caller,
                        BUILTIN,
                        "getStaticFinal",
                        DECLARED_FIELD_BOOTSTRAP,
                        linker,
                    )?),
                ]);
            }
            Self::Field(_) | Self::Final(true) => {
                let (name, desc, ty) = match self {
                    Self::Field(is_static) => {
                        for i in 0..5 {
                            nonnull(i, linker, code);
                        }
                        expected(var_handle::HANDLE, linker, code);
                        (
                            if is_static {
                                "findStaticVarHandle"
                            } else {
                                "findVarHandle"
                            },
                            var_handle::fields::FIND,
                            4,
                        )
                    }
                    _ => {
                        for i in 0..4 {
                            nonnull(i, linker, code);
                        }
                        ("findStaticGetter", method_handle::fields::FIND, 2)
                    }
                };
                code.push(W::Block(BlockType::Result(PAYLOAD)));
                exceptions::open_catch(code);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(3),
                    W::LocalGet(1),
                    W::LocalGet(ty),
                    W::Call(virtual_call(lookup::BUILTIN, name, desc, linker)?),
                    W::Br(2),
                ]);
                exceptions::close_catch(code);
                lookup_failure(3, ty, W::LocalGet(1), linker, code)?;
                if matches!(self, Self::Final(true)) {
                    code.push(W::LocalSet(0));
                    method_handle::fields::read_final(0, W::LocalGet(1), linker, code)?;
                }
            }
            Self::Array => {
                for i in [0, 2, 3] {
                    nonnull(i, linker, code);
                }
                expected(var_handle::HANDLE, linker, code);
                access(3, linker, code)?;
                code.push(W::Call(static_call(
                    caller,
                    FACTORY,
                    "arrayElementVarHandle",
                    var_handle::ARRAY_FACTORY,
                    linker,
                )?));
            }
            Self::Invoke => invoke(linker, code)?,
            Self::Cast => explicit(linker, code)?,
        }
        Ok(vec![])
    }
}

fn expected<R: Read + Seek>(builtin: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let target = linker.classes.load_builtin(builtin);
    code.extend([
        W::LocalGet(2),
        W::Call(linker.class_mirror(target).1),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(BAD, linker, code);
    code.push(W::End);
}

fn access<R: Read + Seek>(
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Block(BlockType::Result(PAYLOAD)));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(index),
        W::Call(virtual_call(
            lookup::BUILTIN,
            "accessClass",
            "(Ljava/lang/Class;)Ljava/lang/Class;",
            linker,
        )?),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let denied = linker.exception(Builtin::IllegalAccessException);
    code.extend([
        W::LocalTee(0),
        W::RefTestNonNull(HeapType::Concrete(denied)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Throw(TAG),
        W::End,
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalAccessError),
        W::LocalGet(0),
        W::RefNull(NULL_REF),
        true,
    ));
    code.extend([W::Throw(TAG), W::End]);
    Ok(())
}

fn invoke<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    for i in 2..5 {
        nonnull(i, linker, code);
    }
    let handle = method_handle::HANDLE;
    let ty = method_type::BUILTIN;
    // Adapt before invoking, preserving variable arity on the adapted handle.
    code.extend([
        W::LocalGet(3),
        W::Call(virtual_call(
            handle,
            "type",
            "()Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalTee(0),
        W::Call(virtual_call(
            ty,
            "returnType",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::LocalGet(2),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(0),
        W::LocalGet(2),
        W::Call(virtual_call(
            ty,
            "changeReturnType",
            "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::Call(virtual_call(
            handle,
            "asType",
            "(Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;",
            linker,
        )?),
        W::LocalGet(3),
        W::Call(virtual_call(handle, "isVarargsCollector", "()Z", linker)?),
        W::Call(virtual_call(
            handle,
            "withVarargs",
            "(Z)Ljava/lang/invoke/MethodHandle;",
            linker,
        )?),
        W::LocalSet(3),
        W::End,
        W::LocalGet(3),
        W::LocalGet(4),
        W::Call(virtual_call(
            handle,
            "invokeWithArguments",
            "([Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?),
    ]);
    Ok(())
}

fn explicit<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    nonnull(2, linker, code);
    code.extend([
        W::LocalGet(2),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ClassCastException),
        W::Call(word("Can not convert to void", linker)),
        code,
    );
    code.extend([W::End, W::Block(BlockType::Result(PAYLOAD))]);
    for p in Primitive::VALUES {
        code.extend([
            W::LocalGet(2),
            W::Call(linker.primitive_mirror(p).1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(3),
        ]);
        // cast::primitive uses slot zero, the unused Lookup parameter.
        cast::primitive(
            Type::Reference(super::super::classes::OBJECT),
            p,
            linker,
            code,
        );
        code.extend([W::Call(linker.wrapper_factory(p)), W::Br(1), W::End]);
    }
    // explicitCastArguments passes reference values through unchecked
    // for an interface destination. A concrete reference still uses Class.cast.
    code.extend([
        W::LocalGet(3),
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::Class, "isInterface", "()Z", linker)?),
        W::BrIf(0),
        W::Drop,
    ]);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(
            Builtin::Class,
            "cast",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?),
        W::End,
    ]);
    Ok(())
}

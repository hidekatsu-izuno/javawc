//! SerializedLambda wire layout and javac's capturing-class callback.
use super::*;
use crate::wasm::bytecode::arrays;

pub(super) const PROXY: Builtin = Builtin::Serialization(Class::Lambda);
const TEXT: &str = "Ljava/lang/String;";
const OBJECTS: &str = "[Ljava/lang/Object;";
pub(super) const FIELDS: platform::Fields = &[
    ("implMethodKind", "I"),
    ("capturedArgs", OBJECTS),
    ("capturingClass", "Ljava/lang/Class;"),
    ("functionalInterfaceClass", TEXT),
    ("functionalInterfaceMethodName", TEXT),
    ("functionalInterfaceMethodSignature", TEXT),
    ("implClass", TEXT),
    ("implMethodName", TEXT),
    ("implMethodSignature", TEXT),
    ("instantiatedMethodType", TEXT),
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Get(u32),
    Count,
    Argument,
    Resolve,
    Text,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, _descriptor => Self;
        (Class::Lambda, "<init>", "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;[Ljava/lang/Object;)V") => Self::Init,
        (Class::Lambda, "toString", STRING) => Self::Text,
        (Class::Lambda, "getImplMethodKind", "()I") => Self::Get(0),
        (Class::Lambda, "getCapturingClass", STRING) => Self::Get(2),
        (Class::Lambda, "getFunctionalInterfaceClass", STRING) => Self::Get(3),
        (Class::Lambda, "getFunctionalInterfaceMethodName", STRING) => Self::Get(4),
        (Class::Lambda, "getFunctionalInterfaceMethodSignature", STRING) => Self::Get(5),
        (Class::Lambda, "getImplClass", STRING) => Self::Get(6),
        (Class::Lambda, "getImplMethodName", STRING) => Self::Get(7),
        (Class::Lambda, "getImplMethodSignature", STRING) => Self::Get(8),
        (Class::Lambda, "getInstantiatedMethodType", STRING) => Self::Get(9),
        (Class::Lambda, "getCapturedArgCount", "()I") => Self::Count,
        (Class::Lambda, "getCapturedArg", "(I)Ljava/lang/Object;") => Self::Argument,
        (Class::Lambda, "readResolve", "()Ljava/lang/Object;") => Self::Resolve,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Resolve => PRIVATE,
            Self::Get(9) => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {
                nonnull(10, linker, code);
                for (slot, local) in [5, 10, 1, 2, 3, 4, 6, 7, 8, 9].into_iter().enumerate() {
                    code.extend([W::LocalGet(0), documents::cast(class), W::LocalGet(local)]);
                    if local == 10 {
                        code.push(W::Call(linker.array_helper(arrays::Helper::Clone)));
                    }
                    code.push(W::StructSet {
                        struct_type_index: class,
                        field_index: slot as u32,
                    });
                }
            }
            Self::Get(slot) => {
                field(class, slot, 0, code);
                if slot == 2 {
                    let name = virtual_call(Builtin::Class, "getName", STRING, linker)?;
                    let replace =
                        virtual_call(Builtin::String, "replace", "(CC)Ljava/lang/String;", linker)?;
                    code.extend([
                        W::Call(name),
                        W::I32Const(46),
                        W::I32Const(47),
                        W::Call(replace),
                    ]);
                }
            }
            Self::Count | Self::Argument => {
                let array = linker.classes.load(OBJECTS)?;
                field(class, 1, 0, code);
                let local = if matches!(self, Self::Argument) { 2 } else { 1 };
                code.push(W::LocalSet(local));
                nonnull(local, linker, code);
                if local == 2 {
                    arrays::check_index(
                        local,
                        1,
                        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
                        code,
                    );
                    code.extend([
                        W::LocalGet(local),
                        documents::cast(array),
                        W::LocalGet(1),
                        W::ArrayGet(array),
                    ]);
                } else {
                    code.extend([W::LocalGet(local), documents::cast(array), W::ArrayLen]);
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Text => {
                use crate::wasm::bytecode::{instant::static_call, language};
                let value = static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(Ljava/lang/Object;)Ljava/lang/String;",
                    linker,
                )?;
                for (label, slot) in [
                    ("SerializedLambda[capturingClass=", 2),
                    (", functionalInterfaceMethod=", 3),
                    (".", 4),
                    (":", 5),
                    (", implementation=", 0),
                    (" ", 6),
                    (".", 7),
                    (":", 8),
                    (", instantiatedMethodType=", 9),
                    (", numCaptured=", 1),
                ] {
                    code.push(W::Call(concat::word(label, linker)));
                    field(class, slot, 0, code);
                    match slot {
                        0 => code.push(W::Call(static_call(
                            class,
                            Builtin::Language(language::Class::MethodHandleInfo),
                            "referenceKindToString",
                            "(I)Ljava/lang/String;",
                            linker,
                        )?)),
                        1 => code.extend([
                            documents::cast(linker.classes.load(OBJECTS)?),
                            W::ArrayLen,
                            W::Call(static_call(
                                class,
                                Builtin::String,
                                "valueOf",
                                "(I)Ljava/lang/String;",
                                linker,
                            )?),
                        ]),
                        _ => code.push(W::Call(value)),
                    }
                }
                code.extend([
                    W::Call(concat::word("]", linker)),
                    W::Call(linker.concatenate_strings(21)),
                ]);
            }
            Self::Resolve => {
                const NAME: &str = "$deserializeLambda$";
                const DESC: &str = "(Ljava/lang/invoke/SerializedLambda;)Ljava/lang/Object;";
                let invalid =
                    linker.exception(Builtin::IoException(exceptions::io::Class::InvalidObject));
                // Only the capturing class may validate the serialized call site.
                for owner in 0..linker.classes.count() {
                    let Some(file) = linker.classes.file(owner) else {
                        continue;
                    };
                    if !file
                        .methods
                        .iter()
                        .any(|m| m.name == NAME && m.descriptor == DESC && m.access & STATIC != 0)
                    {
                        continue;
                    }
                    let target = crate::java::classfile::MethodRef {
                        class: file.name.clone(),
                        name: NAME.into(),
                        descriptor: DESC.into(),
                    };
                    let call = linker.call(owner, &target, linker.classes.is_interface(owner))?;
                    field(class, 2, 0, code);
                    code.extend([
                        W::Call(linker.class_mirror(owner).1),
                        W::RefEq,
                        W::If(BlockType::Empty),
                    ]);
                    exceptions::open_catch(code);
                    code.extend([
                        W::Call(linker.initialize(owner)),
                        W::LocalGet(0),
                        W::Call(call),
                        W::Return,
                    ]);
                    exceptions::close_catch(code);
                    code.push(W::LocalSet(1));
                    code.extend(exceptions::new_throwable(
                        invalid,
                        W::LocalGet(1),
                        W::Call(concat::word(
                            "ReflectiveOperationException during deserialization",
                            linker,
                        )),
                        true,
                    ));
                    code.extend([W::Throw(exceptions::TAG), W::End]);
                }
                code.extend(exceptions::throw_new(invalid));
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}

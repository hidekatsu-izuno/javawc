//! Model traversal and transformation callbacks run in the guest. Keep a
//! separate callback per invocation so nested transforms can reuse a recipe.
use super::*;
mod chain;
pub(in crate::wasm::bytecode::class_file) use chain::chained_method;
const APPLY: &str = "(Ljava/lang/classfile/CompoundElement;Ljava/lang/classfile/ClassFileTransform;)Ljava/lang/classfile/ClassFileBuilder;";
const HOOK: &str = "(Ljava/lang/classfile/ClassFileBuilder;)V";
const ACCEPT: &str =
    "(Ljava/lang/classfile/ClassFileBuilder;Ljava/lang/classfile/ClassFileElement;)V";
const POOL: &str = "()Ljava/lang/classfile/constantpool/ConstantPool;";
const LIST_T: Builtin = Builtin::Collections(Collection::List);
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Then(Class, bool),
    Resolve,
    Stream,
    Pass,
    Pool,
    Proxy(Class, &'static str, &'static str),
    NoParent,
    Empty,
    Apply,
    Run,
    Rewrite(u8),
    Member(bool),
    Code,
    Nested(u32, bool, bool),
    Factory(Class, u32),
    Filter,
    Finish,
}
impl Op {
    pub(in crate::wasm::bytecode::class_file) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let builder = ClassFileBuilder.builtin();
        let base = ClassFileTransform.builtin();
        match self {
            Self::NoParent => {
                c.push(RefNull(NULL_REF));
                optional(id, l, c)?;
            }
            Self::Empty => {}
            Self::Code => {
                nonnull(1, l, c);
                nonnull(2, l, c);
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    LocalGet(2),
                    StructNew(l.builtin_instance(TransformConsumer.builtin())),
                    call(
                        MethodBuilder.builtin(),
                        "withCode",
                        "(Ljava/util/function/Consumer;)Ljava/lang/classfile/MethodBuilder;",
                        l,
                    )?,
                ]);
            }
            Self::Nested(slot, filtered, body) => {
                // Slots 0..2 are dropping, endHandler and ofStateful.
                // Slots 3..6 carry the optional selector and member transforms.
                let arg = u32::from(filtered);
                for i in 0..=arg {
                    nonnull(i, l, c);
                }
                c.extend((0..3).map(|_| RefNull(NULL_REF)));
                c.push(if filtered {
                    LocalGet(0)
                } else {
                    RefNull(NULL_REF)
                });
                for i in 4..7 {
                    if i != slot {
                        c.push(RefNull(NULL_REF));
                        continue;
                    }
                    c.push(LocalGet(arg));
                    if body {
                        c.push(Call(static_call(id,MethodTransform.builtin(),"transformingCode","(Ljava/lang/classfile/CodeTransform;)Ljava/lang/classfile/MethodTransform;",l)?));
                    }
                }
                let kind = if slot == 6 {
                    MethodTransformImpl
                } else {
                    ClassTransformImpl
                };
                c.extend([
                    RefNull(NULL_REF),
                    RefNull(NULL_REF),
                    StructNew(l.builtin_instance(kind.builtin())),
                ]);
            }
            Self::Factory(class, slot) => {
                nonnull(0, l, c);
                for i in 0..9 {
                    c.push(if i == slot {
                        LocalGet(0)
                    } else {
                        RefNull(NULL_REF)
                    });
                }
                c.push(StructNew(l.builtin_instance(class.builtin())));
            }
            Self::Filter | Self::Finish => {
                let end = matches!(self, Self::Finish);
                if !end {
                    route_member(id, l, c)?;
                }
                let slot = u32::from(end);
                field(id, slot, 0, c);
                c.extend([RefIsNull, I32Eqz, If(E)]);
                field(id, slot, 0, c);
                if end {
                    c.extend([
                        LocalGet(1),
                        call(
                            Builtin::Sam(sam::CONSUMER),
                            "accept",
                            "(Ljava/lang/Object;)V",
                            l,
                        )?,
                        End,
                    ]);
                } else {
                    c.extend([
                        LocalGet(2),
                        call(
                            Builtin::Sam(sam::PREDICATE),
                            "test",
                            "(Ljava/lang/Object;)Z",
                            l,
                        )?,
                        If(E),
                        Return,
                        End,
                        End,
                        LocalGet(1),
                        LocalGet(2),
                        call(builder, "with", WITH, l)?,
                        Drop,
                    ]);
                }
            }
            Self::Apply | Self::Stream => {
                return chain::apply(matches!(self, Self::Stream), id, l, c);
            }
            Self::Resolve => return chain::resolve(id, l, c),
            Self::Then(kind, _) => {
                nonnull(1, l, c);
                c.extend((0..7).map(|_| RefNull(NULL_REF)));
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    StructNew(l.builtin_instance(kind.builtin())),
                ]);
            }
            Self::Proxy(owner, name, desc) => return chain::proxy(id, owner, name, desc, l, c),
            Self::Pass => {
                nonnull(1, l, c);
                field(id, 1, 0, c);
                field(id, 0, 0, c);
                c.extend([LocalGet(1), call(base, "accept", ACCEPT, l)?, LocalGet(0)]);
            }
            Self::Pool => {
                field(id, 0, 0, c);
                c.push(call(
                    builder,
                    "constantPool",
                    "()Ljava/lang/classfile/constantpool/ConstantPoolBuilder;",
                    l,
                )?);
            }
            Self::Run => {
                c.push(LocalGet(1));
                field(id, 0, 0, c);
                field(id, 1, 0, c);
                c.extend([call(builder, "transform", APPLY, l)?, Drop]);
            }
            Self::Rewrite(mode) => {
                let handler = if mode == 0 { 2 } else { 3 };
                for i in 1..=handler {
                    nonnull(i, l, c);
                }
                c.extend([LocalGet(1),Call(static_call(id,CPB,"of","(Ljava/lang/classfile/ClassModel;)Ljava/lang/classfile/constantpool/ConstantPoolBuilder;",l)?),LocalSet(handler+1),LocalGet(0)]);
                match mode {
                    0 => c.extend([
                        LocalGet(1),
                        call(ClassModel.builtin(), "thisClass", ENTRY, l)?,
                    ]),
                    1 => c.push(LocalGet(2)),
                    _ => c.extend([
                        LocalGet(handler + 1),
                        LocalGet(2),
                        call(CPB, "classEntry", CLASS_DESC, l)?,
                    ]),
                }
                c.extend([
                    LocalGet(handler + 1),
                    LocalGet(1),
                    LocalGet(handler),
                    StructNew(l.builtin_instance(TransformConsumer.builtin())),
                    call(File.builtin(), "build", BUILD, l)?,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Member(method) => {
                nonnull(1, l, c);
                nonnull(2, l, c);
                let class = ClassBuilder.builtin();
                let model = if method { MethodModel } else { FieldModel }.builtin();
                c.push(LocalGet(0));
                for name in if method {
                    ["methodName", "methodType"]
                } else {
                    ["fieldName", "fieldType"]
                } {
                    c.extend([LocalGet(1), call(model, name, UTF8, l)?]);
                }
                if method {
                    c.extend([
                        LocalGet(1),
                        call(model, "flags", FLAG, l)?,
                        call(AccessFlags.builtin(), "flagsMask", "()I", l)?,
                    ]);
                }
                c.extend([
                    LocalGet(1),
                    LocalGet(2),
                    StructNew(l.builtin_instance(TransformConsumer.builtin())),
                ]);
                c.push(if method {
        call(class,"withMethod","(Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;ILjava/util/function/Consumer;)Ljava/lang/classfile/ClassBuilder;",l)?
    }else{
        call(class,"withField","(Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/lang/classfile/constantpool/Utf8Entry;Ljava/util/function/Consumer;)Ljava/lang/classfile/ClassBuilder;",l)?
    });
            }
        }
        Ok(vec![])
    }
}

fn route_member<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    for (slot, model, owner, name, desc) in [
        (
            4,
            MethodModel,
            ClassBuilder,
            "transformMethod",
            "(Ljava/lang/classfile/MethodModel;Ljava/lang/classfile/MethodTransform;)Ljava/lang/classfile/ClassBuilder;",
        ),
        (
            5,
            FieldModel,
            ClassBuilder,
            "transformField",
            "(Ljava/lang/classfile/FieldModel;Ljava/lang/classfile/FieldTransform;)Ljava/lang/classfile/ClassBuilder;",
        ),
        (
            6,
            CodeModel,
            MethodBuilder,
            "transformCode",
            "(Ljava/lang/classfile/CodeModel;Ljava/lang/classfile/CodeTransform;)Ljava/lang/classfile/MethodBuilder;",
        ),
    ] {
        field(id, slot, 0, c);
        c.extend([RefIsNull, I32Eqz, If(E), LocalGet(2)]);
        let ty = l.classes.load_builtin(model.builtin());
        l.type_test(ty, c);
        c.push(If(E));
        field(id, 3, 0, c);
        c.extend([RefIsNull, If(BlockType::Result(INT)), I32Const(1), Else]);
        field(id, 3, 0, c);
        c.extend([
            LocalGet(2),
            call(
                Builtin::Sam(sam::PREDICATE),
                "test",
                "(Ljava/lang/Object;)Z",
                l,
            )?,
            End,
            If(E),
            LocalGet(1),
            LocalGet(2),
        ]);
        field(id, slot, 0, c);
        c.extend([
            call(owner.builtin(), name, desc, l)?,
            Drop,
            Return,
            End,
            End,
            End,
        ]);
    }
    Ok(())
}

pub(super) fn copy_member<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    for (model, imp, name, desc) in [
        (
            FieldModel,
            FieldTransformImpl,
            "transformField",
            "(Ljava/lang/classfile/FieldModel;Ljava/lang/classfile/FieldTransform;)Ljava/lang/classfile/ClassBuilder;",
        ),
        (
            MethodModel,
            MethodTransformImpl,
            "transformMethod",
            "(Ljava/lang/classfile/MethodModel;Ljava/lang/classfile/MethodTransform;)Ljava/lang/classfile/ClassBuilder;",
        ),
    ] {
        let ty = l.classes.load_builtin(model.builtin());
        c.push(LocalGet(1));
        l.type_test(ty, c);
        c.extend([
            If(E),
            LocalGet(0),
            LocalGet(1),
            StructNewDefault(l.builtin_instance(imp.builtin())),
            call(ClassBuilder.builtin(), name, desc, l)?,
            Return,
            End,
        ]);
    }
    Ok(())
}

// Code contains constant pool indices throughout (instructions, exception
// handlers and nested attributes). Copy only under the original index space.
pub(super) fn copy_code<R: Read + Seek>(
    item: u32,
    tail: u32,
    pool: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let ty = l.builtin_instance(Bound(Kind::Code).builtin());
    c.extend([
        LocalGet(item),
        RefTestNonNull(HeapType::Concrete(ty)),
        If(E),
    ]);
    field(ty, 4, item, c);
    let method = l.builtin_instance(ParsedMethod.builtin());
    c.extend([
        cast(method),
        StructGet {
            struct_type_index: method,
            field_index: MEMBER_PARENT,
        },
        call(ClassModel.builtin(), "constantPool", POOL, l)?,
        LocalSet(pool),
        LocalGet(2),
        LocalGet(pool),
        call(
            CPB,
            "canWriteDirect",
            "(Ljava/lang/classfile/constantpool/ConstantPool;)Z",
            l,
        )?,
        I32Eqz,
        If(E),
    ]);
    throw(Builtin::UnsupportedOperationException, l, c);
    c.extend([End, LocalGet(pool), LocalGet(tail)]);
    field(ty, 9, item, c);
    c.extend([I32Const(4), I32Sub, LocalGet(pool)]);
    field(ty, 9, item, c);
    c.extend([
        I32Const(4),
        I32Sub,
        call(ClassReader.builtin(), "readInt", "(I)I", l)?,
        I32Const(4),
        I32Add,
        call(
            ClassReader.builtin(),
            "copyBytesTo",
            "(Ljava/lang/classfile/BufWriter;II)V",
            l,
        )?,
        Br(1),
        End,
    ]);
    Ok(())
}

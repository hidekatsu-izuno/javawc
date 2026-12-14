//! Views of constant-pool members attached to bytecode instructions.
use super::super::memberentry::Class as Entry;
use super::*;

const METHOD: Builtin = Builtin::ClassFileApi(class_file::Class::MethodTypeDesc);
const CLASS: Builtin = Builtin::ClassFileApi(class_file::Class::ClassDesc);
const MEMBER: Builtin = Builtin::MemberEntry(Entry::MemberRefEntry);
const DYNAMIC: Builtin = Builtin::MemberEntry(Entry::DynamicConstantPoolEntry);
const BSM: Builtin = Builtin::MemberEntry(Entry::BootstrapMethodEntry);
const METHOD_SYMBOL: &str = "()Ljava/lang/constant/MethodTypeDesc;";
const TEXT: &str = "()Ljava/lang/String;";
fn call<R: Read + Seek>(
    kind: Builtin,
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(kind, name, desc, l)?))
}
pub(super) fn get<R: Read + Seek>(
    kind: Kind,
    name: &str,
    desc: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if matches!(kind, LocalVariable | LocalVariableType) {
        let (ty, method, descriptor) = if kind == LocalVariable {
            (
                CLASS,
                "ofDescriptor",
                "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",
            )
        } else {
            (
                Builtin::MemberEntry(Entry::Signature),
                "parseFrom",
                "(Ljava/lang/String;)Ljava/lang/classfile/Signature;",
            )
        };
        field(class, REF + 2, 0, c);
        c.extend([
            call(
                Builtin::ClassFileApi(class_file::Class::Utf8Entry),
                "stringValue",
                TEXT,
                l,
            )?,
            W::Call(static_call(class, ty, method, descriptor, l)?),
        ]);
        return Ok(vec![]);
    }
    let source = if kind == InvokeDynamicInstruction {
        DYNAMIC
    } else {
        MEMBER
    };
    let interface = l
        .classes
        .load_builtin(Builtin::MemberEntry(Entry::InterfaceMethodRefEntry));
    match name {
        "count" => return count(class, l, c),
        "field" | "method" | "invokedynamic" => field(class, REF, 0, c),
        "owner" | "name" | "type" => {
            field(class, REF, 0, c);
            c.push(call(source, name, desc, l)?)
        }
        "isInterface" => {
            field(class, REF, 0, c);
            l.type_test(interface, c)
        }
        "typeSymbol" if kind == InvokeInstruction => {
            field(class, REF, 0, c);
            l.type_test(interface, c);
            c.push(W::If(BlockType::Result(PAYLOAD)));
            field(class, REF, 0, c);
            c.push(call(
                Builtin::MemberEntry(Entry::InterfaceMethodRefEntry),
                name,
                desc,
                l,
            )?);
            c.push(W::Else);
            field(class, REF, 0, c);
            c.extend([
                call(Builtin::MemberEntry(Entry::MethodRefEntry), name, desc, l)?,
                W::End,
            ])
        }
        "typeSymbol" => {
            field(class, REF, 0, c);
            let entry = if kind == FieldInstruction {
                Entry::FieldRefEntry
            } else {
                Entry::InvokeDynamicEntry
            };
            c.push(call(Builtin::MemberEntry(entry), name, desc, l)?)
        }
        "bootstrapMethod" | "bootstrapArgs" => {
            field(class, REF, 0, c);
            c.push(call(
                DYNAMIC,
                "bootstrap",
                "()Ljava/lang/classfile/BootstrapMethodEntry;",
                l,
            )?);
            if name == "bootstrapMethod" {
                c.extend([
                    call(
                        BSM,
                        name,
                        "()Ljava/lang/classfile/constantpool/MethodHandleEntry;",
                        l,
                    )?,
                    call(
                        Builtin::MemberEntry(Entry::MethodHandleEntry),
                        "asSymbol",
                        desc,
                        l,
                    )?,
                ])
            } else {
                let list = contract("java/util/List");
                let iter = contract("java/util/Iterator");
                let array = contract("java/util/ArrayList");
                let ty = l.builtin_instance(array);
                let ctor = crate::java::classfile::MethodRef {
                    class: array.name().into(),
                    name: "<init>".into(),
                    descriptor: "()V".into(),
                };
                let init = l
                    .construct(ty, &ctor, ty, ty)?
                    .expect("ArrayList constructor");
                c.extend([
                    call(BSM, "arguments", desc, l)?,
                    call(list, "iterator", "()Ljava/util/Iterator;", l)?,
                    W::LocalSet(1),
                    W::StructNewDefault(ty),
                    W::LocalTee(2),
                    W::Call(init),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(1),
                    call(iter, "hasNext", "()Z", l)?,
                    W::I32Eqz,
                    W::BrIf(1),
                    W::LocalGet(2),
                    W::LocalGet(1),
                    call(iter, "next", "()Ljava/lang/Object;", l)?,
                    call(
                        Builtin::ClassFileApi(class_file::Class::LoadableConstantEntry),
                        "constantValue",
                        "()Ljava/lang/constant/ConstantDesc;",
                        l,
                    )?,
                    call(list, "add", "(Ljava/lang/Object;)Z", l)?,
                    W::Drop,
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(2),
                    W::Call(static_call(
                        class,
                        contract("java/util/Collections"),
                        "unmodifiableList",
                        "(Ljava/util/List;)Ljava/util/List;",
                        l,
                    )?),
                ]);
                return Ok(vec![PAYLOAD; 2]);
            }
        }
        _ => anyhow::bail!(
            "unknown member instruction getter {}.{name}{desc}",
            kind.name()
        ),
    }
    Ok(vec![])
}

// invokeinterface counts the receiver and the JVM slots occupied by its
// arguments. Arrays always take one slot, including double[] and long[].
fn count<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, 0, 0, c);
    constant(OP, "INVOKEINTERFACE", l, c);
    c.extend([
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        call(
            Builtin::Instruction(Class::Api(InvokeInstruction)),
            "typeSymbol",
            METHOD_SYMBOL,
            l,
        )?,
        W::LocalTee(1),
        call(METHOD, "parameterCount", "()I", l)?,
        W::LocalSet(2),
        W::I32Const(1),
        W::LocalSet(3),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(2),
        call(
            METHOD,
            "parameterType",
            "(I)Ljava/lang/constant/ClassDesc;",
            l,
        )?,
        call(CLASS, "descriptorString", TEXT, l)?,
        W::I32Const(0),
        call(Builtin::String, "charAt", "(I)C", l)?,
        W::LocalTee(4),
        W::I32Const('J' as i32),
        W::I32Eq,
        W::LocalGet(4),
        W::I32Const('D' as i32),
        W::I32Eq,
        W::I32Or,
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(3),
        W::I32Add,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(3),
    ]);
    Ok(vec![PAYLOAD, INT, INT, INT])
}

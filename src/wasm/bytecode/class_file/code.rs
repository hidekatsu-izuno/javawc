//! Materialization of method code and its immutable instruction views.
use super::super::{boxing::Primitive, instruction, memberentry, opcodes};
use super::*;
use decoded as host;
use host::Kind as OpKind;
const NIL: W<'static> = W::RefNull(NULL_REF);
const INT: ValType = ValType::I32;
const PARENT: u32 = 4;
const ITEMS: u32 = 5;
const HANDLERS: u32 = 6;
const INDEX: u32 = 2;
const COUNT: u32 = 3;
const ARRAY_LOCAL: u32 = 4;
const LABELS: u32 = 5;
const OPCODE: u32 = 6;
const KIND: u32 = 7;
const A: u32 = 8;
const B: u32 = 9;
const C: u32 = 10;
const D: u32 = 11;
const X: u32 = 12;
const Y: u32 = 13;
const Z: u32 = 14;
const U: u32 = 15;
const POS: u32 = 16;
const CASES: u32 = 17;
const SIZE: u32 = 18;
const CALLER: Builtin = Builtin::ClassFileApi(Bound(Kind::Code));

fn query(class: u32, p: i32, c: &mut Vec<W<'static>>) {
    field(class, 1, 0, c);
    c.push(W::RefAsNonNull);
    field(class, 3, 0, c);
    c.extend([W::I32Const(host::BASE), W::I32Add, W::I32Const(p)]);
}
fn read<R: Read + Seek>(class: u32, p: i32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    query(class, p, c);
    c.extend([
        W::LocalGet(INDEX),
        W::Call(l.import(Import::ClassFileNumber)),
    ])
}
fn text<R: Read + Seek>(
    class: u32,
    p: i32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    query(class, p, c);
    c.push(W::LocalGet(INDEX));
    chars(l, c)?;
    c.push(W::Call(l.import(Import::ClassFileText)));
    Ok(())
}
fn length<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(CALLER, "codeLength", "()I", l)?),
    ]);
    Ok(())
}
fn start(i: u32, n: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Const(0),
        W::LocalSet(i),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(i),
        W::LocalGet(n),
        W::I32GeU,
        W::BrIf(1),
    ])
}
fn end(i: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(i),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(i),
        W::Br(0),
        W::End,
        W::End,
    ])
}
pub(super) fn emit<R: Read + Seek>(
    n: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match n {
        "width" | "tag" | "typeKind" => {
            for (id, tag, ty) in [
                (1, 3, "INT"),
                (2, 5, "LONG"),
                (3, 4, "FLOAT"),
                (4, 6, "DOUBLE"),
                (5, 8, "REFERENCE"),
                (6, 7, "REFERENCE"),
                (0, 17, "REFERENCE"),
            ] {
                field(class, 2, 0, c);
                c.extend([W::I32Const(id), W::I32Eq, W::If(BlockType::Empty)]);
                match n {
                    "width" => c.push(W::I32Const(if matches!(id, 2 | 4) { 2 } else { 1 })),
                    "tag" => c.push(W::I32Const(tag)),
                    _ => {
                        let owner = Builtin::Opcodes(opcodes::Class::TypeKind);
                        let t = l.builtin_instance(owner);
                        c.extend([
                            W::Call(l.initialize(t)),
                            W::GlobalGet(l.object_constant(owner, ty).index),
                        ])
                    }
                }
                c.extend([W::Return, W::End])
            }
            c.push(W::Unreachable)
        }
        "code" => c.extend([
            W::LocalGet(0),
            W::Call(static_call(class, Attributes.builtin(), "code", MAPPER, l)?),
            W::Call(virtual_call(
                AttributedElement.builtin(),
                "findAttribute",
                "(Ljava/lang/classfile/AttributeMapper;)Ljava/util/Optional;",
                l,
            )?),
        ]),
        "parent" => {
            field(class, PARENT, 0, c);
            optional(class, l, c)?
        }

        "codeArray" => {
            let array = l.classes.load("[B")?;
            length(l, c)?;
            c.extend([W::LocalTee(COUNT), l.new_array(array), W::LocalSet(1)]);
            start(INDEX, COUNT, c);
            c.extend([W::LocalGet(1), cast(array), W::LocalGet(INDEX)]);
            read(class, host::BYTE, l, c);
            c.push(W::ArraySet(array));
            end(INDEX, c);
            c.push(W::LocalGet(1));
            return Ok(vec![PAYLOAD, INT, INT]);
        }
        "labelToBci" => {
            nonnull(1, l, c);
            instruction::label_bci(1, l, c)?
        }
        "elementList" => return elements(class, l, c),
        "exceptionHandlers" => {
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(CALLER, "elementList", LIST, l)?),
                W::Drop,
            ]);
            field(class, HANDLERS, 0, c)
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
fn elements<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let arr = l.classes.load("[Ljava/lang/Object;")?;
    cached(class, ITEMS, c, |c| {
        read(class, host::COUNT, l, c);
        c.extend([
            W::LocalTee(COUNT),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            l.exception(Builtin::IllegalArgumentException),
            W::Call(word("Invalid Code attribute", l)),
            c,
        );
        c.push(W::End);
        length(l, c)?;
        c.extend([
            W::I32Const(1),
            W::I32Add,
            W::ArrayNewDefault(arr),
            W::LocalSet(LABELS),
        ]);
        collections::snapshot_list(l, c, |l, c| {
            c.extend([
                W::LocalGet(COUNT),
                W::ArrayNewDefault(arr),
                W::LocalSet(ARRAY_LOCAL),
            ]);
            start(INDEX, COUNT, c);
            read(class, host::KIND, l, c);
            c.push(W::LocalSet(KIND));
            read(class, host::OPCODE, l, c);
            opcodes::from_bytecode(l, c)?;
            c.push(W::LocalSet(OPCODE));
            read(class, host::A, l, c);
            c.push(W::LocalSet(A));
            c.extend([
                W::LocalGet(ARRAY_LOCAL),
                cast(arr),
                W::LocalGet(INDEX),
                W::Block(BlockType::Result(PAYLOAD)),
            ]);
            for &kind in OpKind::ALL {
                c.extend([
                    W::LocalGet(KIND),
                    W::I32Const(kind as i32),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                construct(kind, class, arr, l, c)?;
                c.extend([W::Br(1), W::End])
            }
            c.extend([W::Unreachable, W::End, W::ArraySet(arr)]);
            end(INDEX, c);
            // ExceptionCatch elements precede instructions and are shared by both views.
            c.extend([W::LocalGet(0), cast(class)]);
            collections::snapshot_list(l, c, |l, c| {
                read_at_zero(class, l, c);
                c.extend([
                    W::ArrayNewDefault(arr),
                    W::LocalTee(X),
                    cast(arr),
                    W::I32Const(0),
                    W::LocalGet(ARRAY_LOCAL),
                    cast(arr),
                    W::I32Const(0),
                ]);
                read_at_zero(class, l, c);
                c.extend([
                    W::ArrayCopy {
                        array_type_index_src: arr,
                        array_type_index_dst: arr,
                    },
                    W::LocalGet(X),
                    cast(arr),
                ]);
                Ok(())
            })?;
            c.extend([
                W::StructSet {
                    struct_type_index: class,
                    field_index: HANDLERS,
                },
                W::LocalGet(ARRAY_LOCAL),
                cast(arr),
            ]);
            Ok(())
        })
    })?;
    Ok(vec![
        PAYLOAD, INT, INT, PAYLOAD, PAYLOAD, PAYLOAD, INT, INT, INT, INT, INT, PAYLOAD, PAYLOAD,
        PAYLOAD, PAYLOAD, INT, PAYLOAD, INT,
    ])
}
fn read_at_zero<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    query(class, host::HANDLERS, c);
    c.extend([W::I32Const(0), W::Call(l.import(Import::ClassFileNumber))])
}
fn label<R: Read + Seek>(
    arr: u32,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(LABELS),
        cast(arr),
        W::LocalGet(slot),
        W::ArrayGet(arr),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(LABELS),
        cast(arr),
        W::LocalGet(slot),
    ]);
    instruction::new_decoded("Label", OPCODE, [Some(slot), None, None, None, None], l, c)?;
    c.extend([
        W::ArraySet(arr),
        W::End,
        W::LocalGet(LABELS),
        cast(arr),
        W::LocalGet(slot),
        W::ArrayGet(arr),
    ]);
    Ok(())
}
fn construct<R: Read + Seek>(
    kind: OpKind,
    class: u32,
    arr: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use OpKind::*;
    let mut args = [None; 5];
    let mut set = |items: &[u32]| {
        for (i, &item) in items.iter().enumerate() {
            args[i] = Some(item)
        }
    };
    match kind {
        LabelTarget | BranchInstruction | JsrInstruction => {
            label(arr, A, l, c)?;
            c.push(W::LocalSet(X));
            set(&[X])
        }
        LineNumber
        | ArgumentConstantInstruction
        | LoadInstruction
        | StoreInstruction
        | RetInstruction => set(&[A]),
        IncrementInstruction => {
            read(class, host::B, l, c);
            c.push(W::LocalSet(B));
            set(&[A, B])
        }
        NewPrimitiveArrayInstruction => {
            let t = Builtin::Opcodes(opcodes::Class::TypeKind);
            c.extend([
                W::LocalGet(A),
                W::Call(static_call(
                    class,
                    t,
                    "fromNewarrayCode",
                    "(I)Ljava/lang/classfile/TypeKind;",
                    l,
                )?),
                W::LocalSet(X),
            ]);
            set(&[X])
        }
        NewObjectInstruction
        | NewReferenceArrayInstruction
        | NewMultiArrayInstruction
        | TypeCheckInstruction => {
            text(class, 0, l, c)?;
            class_entry(l, c);
            c.push(W::LocalSet(X));
            set(if kind == NewMultiArrayInstruction {
                &[X, A]
            } else {
                &[X]
            })
        }
        FieldInstruction | InvokeInstruction | InvokeDynamicInstruction => {
            if kind != InvokeDynamicInstruction {
                text(class, 0, l, c)?;
                class_entry(l, c);
                c.push(W::LocalSet(X))
            }
            for (property, slot) in [(1, Y), (2, Z)] {
                text(class, property, l, c)?;
                utf8_entry(l, c);
                c.push(W::LocalSet(slot))
            }
            if kind == InvokeDynamicInstruction {
                read(class, host::B, l, c);
                c.push(W::LocalSet(B));
                memberentry::create_dynamic(Y, Z, A, B, l, c)?
            } else {
                memberentry::create_member(kind == InvokeInstruction, X, Y, Z, Some(A), l, c)?
            }
            c.push(W::LocalSet(X));
            set(&[X])
        }
        LoadConstantInstruction => {
            constant(class, A, false, l, c)?;
            c.push(W::LocalSet(X));
            set(&[X])
        }
        LocalVariable | LocalVariableType => {
            for (p, slot) in [(0, X), (1, Y)] {
                text(class, p, l, c)?;
                utf8_entry(l, c);
                c.push(W::LocalSet(slot))
            }
            for (p, slot) in [(host::B, Z), (host::C, U)] {
                read(class, p, l, c);
                c.push(W::LocalSet(B));
                label(arr, B, l, c)?;
                c.push(W::LocalSet(slot))
            }
            set(&[A, X, Y, Z, U])
        }
        ExceptionCatch => {
            label(arr, A, l, c)?;
            c.push(W::LocalSet(X));
            for (property, slot) in [(host::B, Y), (host::C, Z)] {
                read(class, property, l, c);
                c.push(W::LocalSet(B));
                label(arr, B, l, c)?;
                c.push(W::LocalSet(slot))
            }
            read(class, host::D, l, c);
            c.push(W::If(BlockType::Result(PAYLOAD)));
            text(class, 0, l, c)?;
            class_entry(l, c);
            c.extend([W::Else, NIL, W::End]);
            optional(class, l, c)?;
            c.push(W::LocalSet(U));
            set(&[X, Y, Z, U])
        }
        LookupSwitchInstruction | TableSwitchInstruction => {
            label(arr, A, l, c)?;
            c.push(W::LocalSet(X));
            read(class, host::D, l, c);
            c.push(W::LocalSet(SIZE));
            collections::snapshot_list(l, c, |l, c| {
                c.extend([
                    W::LocalGet(SIZE),
                    W::ArrayNewDefault(arr),
                    W::LocalSet(CASES),
                ]);
                start(POS, SIZE, c);
                for (p, slot) in [(host::CASE, C), (host::CASE + 1, D)] {
                    query(class, p, c);
                    c.extend([
                        W::LocalGet(POS),
                        W::I32Const(2),
                        W::I32Mul,
                        W::I32Add,
                        W::LocalGet(INDEX),
                        W::Call(l.import(Import::ClassFileNumber)),
                        W::LocalSet(slot),
                    ])
                }
                label(arr, D, l, c)?;
                c.extend([
                    W::LocalSet(Z),
                    W::LocalGet(CASES),
                    cast(arr),
                    W::LocalGet(POS),
                ]);
                instruction::new_decoded(
                    "SwitchCase",
                    OPCODE,
                    [Some(C), Some(Z), None, None, None],
                    l,
                    c,
                )?;
                c.push(W::ArraySet(arr));
                end(POS, c);
                c.extend([W::LocalGet(CASES), cast(arr)]);
                Ok(())
            })?;
            c.push(W::LocalSet(Y));
            if kind == TableSwitchInstruction {
                read(class, host::B, l, c);
                c.push(W::LocalSet(B));
                read(class, host::C, l, c);
                c.push(W::LocalSet(C));
                set(&[B, C, X, Y])
            } else {
                set(&[X, Y])
            }
        }
        _ => {}
    }
    instruction::new_decoded(kind.name(), OPCODE, args, l, c)
}
pub(super) fn constant<R: Read + Seek>(
    class: u32,
    kind: u32,
    attribute: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // ConstantValue attributes and ldc use the same decoded operand shape.
    let read = |class, p, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
        if attribute {
            pool::number(class, p, l, c)
        } else {
            self::read(class, p, l, c)
        }
    };
    c.push(W::Block(BlockType::Result(PAYLOAD)));
    for (tag, p) in [
        (1, Primitive::Int),
        (2, Primitive::Long),
        (3, Primitive::Float),
        (4, Primitive::Double),
    ] {
        c.extend([
            W::LocalGet(kind),
            W::I32Const(tag),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        read(class, host::D, l, c);
        read(class, host::B, l, c);
        if matches!(p, Primitive::Long | Primitive::Double) {
            c.push(W::I64ExtendI32U);
            read(class, host::C, l, c);
            c.extend([W::I64ExtendI32U, W::I64Const(32), W::I64Shl, W::I64Or]);
        }
        match p {
            Primitive::Float => c.push(W::F32ReinterpretI32),
            Primitive::Double => c.push(W::F64ReinterpretI64),
            _ => {}
        }
        c.extend([
            W::Call(static_call(
                class,
                Builtin::Wrapper(p),
                "valueOf",
                &p.factory_descriptor(),
                l,
            )?),
            W::I32Const(tag),
            W::StructNew(l.builtin_instance(LiteralValue(tag as u8).builtin())),
            W::Br(1),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(kind),
        W::I32Const(5),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    read(class, host::D, l, c);
    if attribute {
        pool::text(class, l, c)?;
    } else {
        text(class, 0, l, c)?;
    }
    c.extend([
        W::RefAsNonNull,
        W::StructNew(l.runtime_string()),
        W::I32Const(5),
        W::StructNew(l.builtin_instance(LiteralValue(5).builtin())),
        W::Br(1),
        W::End,
    ]);
    if attribute {
        c.extend([W::Unreachable, W::End]);
        return Ok(());
    }
    read(class, host::D, l, c);
    c.extend([
        W::Block(BlockType::Result(PAYLOAD)),
        W::LocalGet(kind),
        W::I32Const(6),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    text(class, 0, l, c)?;
    class_entry(l, c);
    c.extend([
        W::Call(virtual_call(
            ClassEntry.builtin(),
            "asSymbol",
            "()Ljava/lang/constant/ClassDesc;",
            l,
        )?),
        W::Br(1),
        W::End,
        NIL,
        W::End,
        W::LocalGet(kind),
        W::StructNew(l.builtin_instance(ParsedConstant.builtin())),
        W::End,
    ]);
    Ok(())
}

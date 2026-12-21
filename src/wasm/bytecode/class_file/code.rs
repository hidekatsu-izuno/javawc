//! Materialization of method code and its immutable instruction views.
use super::super::{instruction, opcodes};
use super::*;
use decoded as host;
use host::Kind as OpKind;
use crate::wasm::bytecode::NIL;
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
const POOL: u32 = 19;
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
fn length<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(CALLER, "codeLength", "()I", l)?),
    ]);
    Ok(())
}
pub(super) fn start(i: u32, n: u32, c: &mut Vec<W<'static>>) {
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
pub(super) fn end(i: u32, c: &mut Vec<W<'static>>) {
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
        labels(0, arr, l, c)?;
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
        PAYLOAD, PAYLOAD, INT, PAYLOAD, INT, PAYLOAD,
    ])
}
fn read_at_zero<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    query(class, host::HANDLERS, c);
    c.extend([W::I32Const(0), W::Call(l.import(Import::ClassFileNumber))])
}
// Share the label array between the instruction and stack map views, regardless
// of which is read first. Both emitters reserve local 5 for this array.
pub(super) fn labels<R: Read + Seek>(
    owner: u32, arr: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.builtin_instance(CALLER);
    field(class, 8, owner, c);
    c.extend([
        W::LocalTee(LABELS), W::RefIsNull, W::If(BlockType::Empty),
        W::LocalGet(owner), cast(class), W::LocalGet(owner),
        W::Call(virtual_call(CALLER, "codeLength", "()I", l)?),
        W::I32Const(1), W::I32Add, W::ArrayNewDefault(arr), W::LocalTee(LABELS),
        W::StructSet { struct_type_index: class, field_index: 8 }, W::End,
    ]);
    Ok(())
}
pub(super) fn label<R: Read + Seek>(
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
        TypeAnnotationAttribute => {
            // Traversal and findAttribute must expose the same cached instance.
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(CALLER, "attributes", LIST, l)?),
                W::LocalGet(A),
                W::Call(virtual_call(
                    Builtin::Collections(Collection::List),
                    "get",
                    "(I)Ljava/lang/Object;",
                    l,
                )?),
            ]);
            return Ok(());
        }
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
        FieldInstruction
        | InvokeInstruction
        | InvokeDynamicInstruction
        | LoadConstantInstruction
        | NewObjectInstruction
        | NewReferenceArrayInstruction
        | NewMultiArrayInstruction
        | TypeCheckInstruction => {
            pool_entry(class, None, l, c)?;
            c.push(W::LocalSet(X));
            set(if kind == NewMultiArrayInstruction {
                &[X, A]
            } else {
                &[X]
            })
        }
        CharacterRange => {
            // The two label positions share a single packed operand.
            c.extend([W::LocalGet(A), W::I32Const(16), W::I32ShrU, W::LocalSet(B)]);
            label(arr, B, l, c)?;
            c.extend([W::LocalSet(X), W::LocalGet(A), W::I32Const(0xffff), W::I32And, W::LocalSet(B)]);
            label(arr, B, l, c)?;
            c.push(W::LocalSet(Y));
            for (property, slot) in [(host::B, B), (host::C, C), (host::D, D)] {
                read(class, property, l, c);
                c.push(W::LocalSet(slot));
            }
            set(&[X, Y, B, C, D])
        }
        LocalVariable | LocalVariableType => {
            for (high, slot) in [(true, X), (false, Y)] {
                pool_entry(class, Some(high), l, c)?;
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
            pool_entry(class, None, l, c)?;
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


// Resolve through the declaring class once per traversal. Methods with no
// pool operands can still be traversed without materializing the pool.
fn pool_entry<R: Read + Seek>(
    class: u32,
    packed_high: Option<bool>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let method = l.builtin_instance(ParsedMethod.builtin());
    c.extend([W::LocalGet(POOL), W::RefIsNull, W::If(BlockType::Empty)]);
    field(class, PARENT, 0, c);
    c.extend([
        cast(method),
        W::StructGet {
            struct_type_index: method,
            field_index: MEMBER_PARENT,
        },
        W::Call(virtual_call(
            ParsedClass.builtin(),
            "constantPool",
            "()Ljava/lang/classfile/constantpool/ConstantPool;",
            l,
        )?),
        W::LocalSet(POOL),
        W::End,
        W::LocalGet(POOL),
    ]);
    read(class, host::D, l, c);
    // Local-variable rows pack the name and descriptor indices in one operand.
    match packed_high {
        Some(true) => c.extend([W::I32Const(16), W::I32ShrU]),
        Some(false) => c.extend([W::I32Const(0xffff), W::I32And]),
        None => {}
    }
    c.push(W::Call(virtual_call(
        ParsedPool.builtin(),
        "entryByIndex",
        "(I)Ljava/lang/classfile/constantpool/PoolEntry;",
        l,
    )?));
    Ok(())
}

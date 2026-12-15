//! Restore platform state from Java object streams.

mod array_deques;
mod bit_sets;
mod enum_maps;
mod hash_maps;
mod hash_sets;
mod hashtables;
mod identity_maps;
mod priority_queues;
mod trees;
mod vectors;

pub(super) use array_deques::read as read_array_deque;
pub(super) use bit_sets::read as read_bit_set;
pub(super) use enum_maps::read as read_enum_map;
pub(super) use hash_maps::read as read_hash_map;
pub(super) use hash_sets::read as read_hash_set;
pub(super) use hashtables::read as read_hashtable;
pub(super) use identity_maps::read as read_identity_hash_map;
pub(super) use priority_queues::read as read_priority_queue;
pub(super) use trees::read as read_tree;
pub(super) use vectors::read as read_vector;

use super::*;
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::language::management::rmi::wire::Projection;
use crate::wasm::bytecode::{collections::Class as Collection, resource::serialization::platform};

// Report the Java backing array before allocation, even when the guest
// represents it using a different element type or physical capacity.
fn check_array<R: Read + Seek>(
    descriptor: &str,
    length: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    if linker.classes.target_release() < 9 {
        return Ok(Vec::new());
    }
    let array = linker.classes.load(descriptor)?;
    let mut check = vec![W::LocalGet(0), W::Call(linker.class_mirror(array).1)];
    check.extend(length);
    check.push(W::Call(linker.object_graph(Helper::Check)));
    Ok(check)
}

const OBJECT_ARRAY: &str = "[Ljava/lang/Object;";
const ENTRY_ARRAY: &str = "[Ljava/util/Map$Entry;";

const INSTANCE: u32 = 1;
const KEY: u32 = 2;
const PRIMITIVE: u32 = 4;
const VALUE: u32 = 5;
const MODE: u32 = 6;
const STATE: u32 = 7;
const LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const LINKED_LIST: Builtin = Builtin::Collections(Collection::LinkedList);
const SINGLETON: Builtin = Builtin::Collections(Collection::SingletonList);
const ARRAY_VIEW: Builtin = Builtin::Collections(Collection::ArraysList);

pub(super) fn apply<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<Body> {
    let builtin = linker
        .classes
        .builtin(class)
        .expect("platform stream class");
    let descriptor = platform::linked(class, linker).expect("platform wire descriptor");
    let mut code = vec![
        W::LocalGet(MODE),
        W::I32Eqz,
        W::LocalGet(MODE),
        W::I32Const(fields::apply::CHECK),
        W::I32Eq,
        W::I32Or,
        W::LocalGet(INSTANCE),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ];
    let equals = linker.string_equals();
    for &(name, shape) in descriptor.fields {
        code.extend([
            W::LocalGet(KEY),
            W::Call(concat::word(name, linker)),
            W::Call(equals),
            W::If(BlockType::Empty),
        ]);
        if builtin == Builtin::Throwable {
            apply_throwable(class, name, linker, &mut code)?;
        } else if builtin == SINGLETON {
            let array = linker.classes.load("[Ljava/lang/Object;")?;
            put(
                class,
                platform::LIST_ELEMENTS,
                INSTANCE,
                [
                    W::LocalGet(VALUE),
                    W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 1,
                    },
                ],
                &mut code,
            );
        } else if builtin == ARRAY_VIEW {
            let array = linker.classes.load("[Ljava/lang/Object;")?;
            code.push(W::LocalGet(VALUE));
            linker.checked_cast(array, STATE, &mut code);
            code.push(W::LocalSet(STATE));
            put(
                class,
                platform::LIST_ELEMENTS,
                INSTANCE,
                [W::LocalGet(STATE)],
                &mut code,
            );
        } else if let Some(slot) = platform::slot(builtin, name) {
            let value = match shape.as_bytes()[0] {
                b'L' | b'[' => vec![W::LocalGet(VALUE)],
                b'Z' => vec![W::LocalGet(PRIMITIVE), W::I64Eqz, W::I32Eqz],
                b'B' => vec![W::LocalGet(PRIMITIVE), W::I32WrapI64, W::I32Extend8S],
                b'S' => vec![W::LocalGet(PRIMITIVE), W::I32WrapI64, W::I32Extend16S],
                b'J' => vec![W::LocalGet(PRIMITIVE)],
                b'F' => vec![W::LocalGet(PRIMITIVE), W::I32WrapI64, W::F32ReinterpretI32],
                b'D' => vec![W::LocalGet(PRIMITIVE), W::F64ReinterpretI64],
                _ => vec![W::LocalGet(PRIMITIVE), W::I32WrapI64],
            };
            put(class, slot, INSTANCE, value, &mut code);
            // Notification.readObject also restores the transient EventObject source.
            if builtin == platform::NOTIFICATION && name == "source" {
                use crate::wasm::bytecode::language::management::jmx::notifications::SOURCE;
                put(class, SOURCE, INSTANCE, [W::LocalGet(VALUE)], &mut code);
            }
        } else if let Some(projection) = Projection::find(builtin, name) {
            projection.decode(class, INSTANCE, VALUE, linker, &mut code)?;
        } else if builtin == INVALID_CLASS && name == "classname" {
            code.extend([
                W::LocalGet(VALUE),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            code.extend([W::LocalGet(VALUE), W::Call(concat::word("; ", linker))]);
            field(class, exceptions::DETAIL_FIELD, INSTANCE, &mut code);
            code.extend([W::Call(linker.concatenate_strings(3)), W::LocalSet(STATE)]);
            put(
                class,
                exceptions::DETAIL_FIELD,
                INSTANCE,
                [W::LocalGet(STATE)],
                &mut code,
            );
            code.push(W::End);
        }
        code.extend([W::Return, W::End]);
    }
    code.push(W::End);
    Ok(Body::new([PAYLOAD, ValType::I32, PAYLOAD], code))
}

fn apply_throwable<R: Read + Seek>(
    class: u32,
    member: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    match member {
        "cause" => {
            code.extend([
                W::LocalGet(VALUE),
                W::LocalGet(INSTANCE),
                W::RefEq,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            put(
                class,
                exceptions::CAUSE_FIELD,
                INSTANCE,
                [W::LocalGet(VALUE)],
                code,
            );
            set_flag(class, exceptions::CAUSE_LOCKED, code);
            code.push(W::End);
        }
        "detailMessage" => put(
            class,
            exceptions::DETAIL_FIELD,
            INSTANCE,
            [W::LocalGet(VALUE)],
            code,
        ),
        "stackTrace" => {
            let array = linker.classes.load("[Ljava/lang/StackTraceElement;")?;
            let element = linker.builtin_instance(Builtin::StackTraceElement);
            code.extend([W::LocalGet(VALUE), W::RefIsNull, W::If(BlockType::Empty)]);
            set_flag(class, exceptions::TRACE_DISABLED, code);
            code.extend([
                W::Else,
                W::LocalGet(VALUE),
                cast(array),
                W::ArrayLen,
                W::I32Const(1),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(VALUE),
                cast(array),
                W::I32Const(0),
                W::ArrayGet(array),
                W::LocalTee(STATE),
                W::RefTestNonNull(HeapType::Concrete(element)),
                W::If(BlockType::Empty),
            ]);
            let line = platform::slot(Builtin::StackTraceElement, "lineNumber").unwrap();
            field(element, line, STATE, code);
            code.extend([W::I32Const(i32::MIN), W::I32Eq, W::If(BlockType::Empty)]);
            set_flag(class, exceptions::TRACE_DISABLED, code);
            code.extend([W::Return, W::End, W::End, W::End]);
            put(
                class,
                exceptions::TRACE_FIELD,
                INSTANCE,
                [W::LocalGet(VALUE)],
                code,
            );
            set_flag(class, exceptions::TRACE_CAPTURED, code);
            code.push(W::End);
        }
        "suppressedExceptions" => {
            code.extend([W::LocalGet(VALUE), W::RefIsNull, W::If(BlockType::Empty)]);
            set_flag(class, exceptions::SUPPRESSION_DISABLED, code);
            code.extend([
                W::Else,
                W::LocalGet(VALUE),
                W::Call(virtual_call(
                    Builtin::Collections(Collection::Collection),
                    "toArray",
                    "()[Ljava/lang/Object;",
                    linker,
                )?),
                W::LocalSet(STATE),
            ]);
            let array = linker.classes.load("[Ljava/lang/Throwable;")?;
            let storage = linker.classes.reference_array().expect("array storage");
            let (length, suppressed) = (8, 9);
            code.extend([
                W::LocalGet(STATE),
                cast(storage),
                W::ArrayLen,
                W::LocalTee(length),
                W::If(BlockType::Empty),
                W::LocalGet(length),
                W::ArrayNewDefault(array),
                W::LocalTee(suppressed),
                cast(array),
                W::I32Const(0),
                W::LocalGet(STATE),
                cast(storage),
                W::I32Const(0),
                W::LocalGet(length),
                W::ArrayCopy {
                    array_type_index_dst: array,
                    array_type_index_src: storage,
                },
            ]);
            put(
                class,
                exceptions::SUPPRESSED_FIELD,
                INSTANCE,
                [W::LocalGet(suppressed)],
                code,
            );
            code.extend([W::End, W::End]);
        }
        _ => unreachable!("Throwable wire field"),
    }
    Ok(())
}

fn set_flag(class: u32, flag: i32, code: &mut Vec<W<'static>>) {
    let mut value = Vec::new();
    field(class, exceptions::FLAGS_FIELD, INSTANCE, &mut value);
    value.extend([W::I32Const(flag), W::I32Or]);
    put(class, exceptions::FLAGS_FIELD, INSTANCE, value, code);
}

pub(super) fn read_list<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(LIST);
    let block = linker.classes.load_builtin(BLOCK);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let (size, input, data, index) = (2, 3, 4, 5);
    let mut code = Vec::new();
    scalar(stream, 4, linker, &mut code)?;
    code.push(W::LocalSet(size));
    // defaultReadObject makes the size visible to callbacks on nested objects.
    put(
        class,
        platform::LIST_SIZE,
        1,
        [W::LocalGet(size)],
        &mut code,
    );
    // The compatibility capacity word is retained in the stream even on JDKs
    // which use the size field to allocate the list.
    begin_custom(stream, block, input, linker, &mut code)?;
    code.extend([
        W::Drop,
        W::LocalGet(size),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    fail(INVALID_OBJECT, "negative ArrayList size", linker, &mut code);
    code.push(W::End);
    if linker.classes.target_release() >= 9 {
        code.extend([W::LocalGet(size), W::If(BlockType::Empty)]);
        code.extend(check_array(OBJECT_ARRAY, [W::LocalGet(size)], linker)?);
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(size),
        W::ArrayNewDefault(array),
        W::LocalSet(data),
    ]);
    fields::loop_over(index, size, &mut code);
    code.extend([
        W::LocalGet(data),
        cast(array),
        W::LocalGet(index),
        W::LocalGet(0),
        W::Call(virtual_call(
            STREAM,
            "readObject",
            "()Ljava/lang/Object;",
            linker,
        )?),
        W::ArraySet(array),
    ]);
    fields::next(index, &mut code);
    put(
        class,
        platform::LIST_ELEMENTS,
        1,
        [W::LocalGet(data)],
        &mut code,
    );
    code.extend([
        W::LocalGet(0),
        W::Call(linker.object_graph(Helper::SkipCustom)),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Ref(class)],
            result: None,
        },
        Body::new([ValType::I32, PAYLOAD, PAYLOAD, ValType::I32], code),
    ))
}

pub(super) fn read_linked_list<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(LINKED_LIST);
    let block = linker.classes.load_builtin(BLOCK);
    let (size, input, index) = (2, 3, 4);
    let append = linker
        .special_call(
            class,
            &MethodRef {
                class: LINKED_LIST.name().into(),
                name: "add".into(),
                descriptor: "(Ljava/lang/Object;)Z".into(),
            },
            false,
        )?
        .0;
    let mut code = Vec::new();
    begin_custom(stream, block, input, linker, &mut code)?;
    code.extend([
        W::LocalTee(size),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    fields::loop_over(index, size, &mut code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(virtual_call(
            STREAM,
            "readObject",
            "()Ljava/lang/Object;",
            linker,
        )?),
        W::Call(append),
        W::Drop,
    ]);
    fields::next(index, &mut code);
    code.extend([
        W::End,
        W::LocalGet(0),
        W::Call(linker.object_graph(Helper::SkipCustom)),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Ref(class)],
            result: None,
        },
        Body::new([ValType::I32, PAYLOAD, ValType::I32], code),
    ))
}

fn begin_custom<R: Read + Seek>(
    stream: u32,
    block: u32,
    input: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(stream, FRAMING, 0, code);
    code.push(W::LocalSet(input));
    block::resume(block, input, code);
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(STREAM, "readInt", "()I", linker)?),
    ]);
    Ok(())
}

pub(super) fn read_coll_ser<R: Read + Seek>(
    stream: u32,
    wire: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Collections(Collection::CollSer));
    let block = linker.classes.load_builtin(BLOCK);
    let array = linker.classes.load(OBJECT_ARRAY)?;
    let (input, size, data, index) = (3, 4, 5, 6);
    let mut code = vec![
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        null(),
        W::Call(linker.object_graph(Helper::ReadSlot)),
        W::LocalSet(input),
    ];
    callback::commit(input, 2, linker, &mut code);
    begin_custom(stream, block, input, linker, &mut code)?;
    code.extend([
        W::LocalTee(size),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    fail(INVALID_OBJECT, "negative length", linker, &mut code);
    code.push(W::End);
    code.extend(check_array(OBJECT_ARRAY, [W::LocalGet(size)], linker)?);
    code.extend([
        W::LocalGet(size),
        W::ArrayNewDefault(array),
        W::LocalSet(data),
    ]);
    fields::loop_over(index, size, &mut code);
    code.extend([
        W::LocalGet(data),
        cast(array),
        W::LocalGet(index),
        W::LocalGet(0),
        W::Call(virtual_call(
            STREAM,
            "readObject",
            "()Ljava/lang/Object;",
            linker,
        )?),
        W::ArraySet(array),
    ]);
    fields::next(index, &mut code);
    put(class, 1, 2, [W::LocalGet(data)], &mut code);
    code.extend([
        W::LocalGet(0),
        W::Call(linker.object_graph(Helper::SkipCustom)),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Ref(wire), Value::Ref(class)],
            result: None,
        },
        Body::new([PAYLOAD, ValType::I32, PAYLOAD, ValType::I32], code),
    ))
}

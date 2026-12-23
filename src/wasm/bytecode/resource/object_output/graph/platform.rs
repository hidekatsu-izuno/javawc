//! Write Java field layouts for supported platform objects.
mod jmx;

mod array_deques;
mod bit_sets;
mod enum_maps;
mod hash_maps;
mod hash_sets;
mod hashtables;
mod identity_maps;
mod lists;
mod priority_queues;
mod trees;
mod vectors;

use super::*;
use crate::wasm::bytecode::{
    collections::Class as Collection, exceptions, language::management::rmi::wire::Projection,
    resource::serialization::platform, stack_trace,
};

const TRACE_ARRAY: &str = "[Ljava/lang/StackTraceElement;";
const OBJECTS: &str = "[Ljava/lang/Object;";

pub(super) fn fields<R: Read + Seek>(
    stream: u32,
    target: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let builtin = linker
        .classes
        .builtin(target)
        .expect("platform stream class");
    match builtin {
        platform::REENTRANT_LOCK => {
            use crate::wasm::bytecode::concurrent::{Class as Lock, locks};
            // Keep the live lock compact. Recreate its sync object only for
            // serialization so replacement hooks and handles see its real type.
            let fair = linker.builtin_instance(Builtin::Concurrent(Lock::LockFairSync));
            let nonfair = linker.builtin_instance(Builtin::Concurrent(Lock::LockNonfairSync));
            let mut sync = Vec::new();
            field(target, locks::FAIR, 1, &mut sync);
            sync.push(W::If(BlockType::Result(PAYLOAD)));
            for class in [fair, nonfair] {
                if class == nonfair {
                    sync.push(W::Else);
                }
                sync.extend([W::RefNull(crate::wasm::bytecode::link::NULL_REF), W::RefNull(crate::wasm::bytecode::link::NULL_REF)]);
                field(target, locks::DEPTH, 1, &mut sync);
                sync.push(W::StructNew(class));
            }
            sync.push(W::End);
            write_member(sync, linker, code);
            Ok(vec![])
        }
        platform::ICC_PROFILE => {
            use crate::wasm::bytecode::{concat,link::NULL_REF};
            // ICC_Profile.writeObject writes the version and two objects.
            // Singletons use a symbolic name, ordinary profiles carry bytes.
            primitive(stream,b'I',[W::I32Const(1)],linker,code)?;
            code.push(W::Block(BlockType::Empty));
            for (name,key,_) in platform::ICC_NAMES {
                let global=linker.object_constant(builtin,key).index;
                code.extend([W::LocalGet(1),W::GlobalGet(global),W::RefEq,W::If(BlockType::Empty)]);
                write_member([W::Call(concat::word(name,linker))],linker,code);
                write_member([W::RefNull(NULL_REF)],linker,code);
                code.extend([W::Br(1),W::End]);
            }
            write_member([W::RefNull(NULL_REF)],linker,code);
            let data=virtual_call(builtin,"getData","()[B",linker)?;
            write_member([W::LocalGet(1),W::Call(data)],linker,code);
            code.push(W::End);
            tag(stream, TC_ENDBLOCKDATA, linker, code)?;
            Ok(vec![])
        }
        platform::OBJECT_NAME => {
            // ObjectName writes its original property order, even for a subclass
            // overriding toString(). Invoke the platform implementation directly.
            let method = MethodRef {
                class: builtin.name().into(),
                name: "toString".into(),
                descriptor: "()Ljava/lang/String;".into(),
            };
            let (text, _) = linker.special_call(target, &method, false)?;
            write_member(vec![W::LocalGet(1), W::Call(text)], linker, code);
            tag(stream, TC_ENDBLOCKDATA, linker, code)?;
            Ok(vec![])
        }
        Builtin::Throwable => throwable(stream, target, linker, code),
        Builtin::Collections(Collection::ArrayList) => lists::array(stream, target, linker, code),
        Builtin::Collections(Collection::LinkedList) => lists::linked(stream, target, linker, code),
        Builtin::Collections(Collection::TreeMap) => trees::write(stream, target, true, linker, code),
        Builtin::Collections(Collection::TreeSet) => trees::write(stream, target, false, linker, code),
        Builtin::Collections(Collection::HashMap) => hash_maps::write(stream, target, linker, code),
        Builtin::Collections(Collection::Hashtable) => hashtables::write(stream, target, linker, code),
        Builtin::Collections(Collection::IdentityHashMap) => {
            identity_maps::write(stream, target, linker, code)
        }
        Builtin::Collections(Collection::EnumMap) => enum_maps::write(stream, target, linker, code),
        Builtin::Collections(Collection::BitSet) => bit_sets::write(stream, target, linker, code),
        Builtin::Collections(Collection::PriorityQueue) => priority_queues::write(stream, target, linker, code),
        Builtin::Collections(Collection::ArrayDeque) => array_deques::write(stream, linker, code),
        Builtin::Collections(Collection::HashSet) => hash_sets::write(stream, target, linker, code),
        Builtin::Collections(Collection::Vector) => vectors::write(stream, target, linker, code),
        Builtin::Collections(Collection::CollSer) => lists::coll_ser(stream, target, linker, code),
        Builtin::Collections(Collection::SingletonList) => lists::singleton(target, linker, code),
        _ => {
            let descriptor = platform::linked(target, linker).expect("platform wire descriptor");
            for &(name, signature) in descriptor.fields {
                let kind = signature.as_bytes()[0];
                let value = if let Some(slot) = platform::slot(builtin, name) {
                    let mut value = Vec::new();
                    field(target, slot, 1, &mut value);
                    value
                } else if let Some(projection) = Projection::find(builtin, name) {
                    projection.encode(target, 1, linker)?
                } else if kind == b'B' {
                    vec![W::I32Const(0)]
                } else {
                    vec![W::RefNull(crate::wasm::bytecode::link::NULL_REF)]
                };
                if matches!(kind, b'L' | b'[') {
                    write_member(value, linker, code);
                } else {
                    primitive(stream, kind, value, linker, code)?;
                }
            }
            if let Some(locals) = jmx::descriptor(builtin, stream, target, linker, code)? {
                return Ok(locals);
            }
            // A writeObject that only calls defaultWriteObject still
            // terminates its custom data, even when the block is empty.
            if descriptor.custom {
                tag(stream, TC_ENDBLOCKDATA, linker, code)?;
            }
            Ok(vec![])
        }
    }
}

fn throwable<R: Read + Seek>(
    stream: u32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let flags = 2;
    let trace = 3;
    let suppressed = 4;
    let (length, copy) = (5, 6);
    let mut cause = Vec::new();
    field(class, exceptions::FLAGS_FIELD, 1, code);
    code.push(W::LocalSet(flags));
    cause.extend([
        W::LocalGet(flags),
        W::I32Const(exceptions::CAUSE_LOCKED),
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(class, exceptions::CAUSE_FIELD, 1, &mut cause);
    cause.extend([W::Else, W::LocalGet(1), W::End]);
    write_member(cause, linker, code);
    let mut message = Vec::new();
    field(class, exceptions::DETAIL_FIELD, 1, &mut message);
    write_member(message, linker, code);

    let trace_array = linker.classes.load(TRACE_ARRAY)?;
    let array_storage = linker.classes.reference_array().expect("array storage");
    let mut value = vec![
        W::LocalGet(flags),
        W::I32Const(exceptions::TRACE_DISABLED),
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
    ];
    let element = linker.builtin_instance(Builtin::StackTraceElement);
    let empty = concat::word("", linker);
    let null = W::RefNull(crate::wasm::bytecode::link::NULL_REF);
    value.extend([
        W::Call(empty),
        W::Call(empty),
        null.clone(),
        W::I32Const(i32::MIN),
        null.clone(),
        null.clone(),
        null.clone(),
        W::I32Const(0),
        W::StructNew(element),
        W::ArrayNewFixed {
            array_type_index: trace_array,
            array_size: 1,
        },
        W::Else,
        W::LocalGet(1),
        W::Call(linker.stack_capture(stack_trace::Capture::Ensure)),
        W::Drop,
    ]);
    field(class, exceptions::TRACE_FIELD, 1, &mut value);
    value.extend([
        W::LocalTee(trace),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::ArrayNewFixed {
            array_type_index: trace_array,
            array_size: 0,
        },
        W::Else,
        W::LocalGet(trace),
        cast(array_storage),
        W::ArrayLen,
        W::LocalTee(length),
        W::ArrayNewDefault(trace_array),
        W::LocalTee(copy),
        cast(trace_array),
        W::I32Const(0),
        W::LocalGet(trace),
        cast(array_storage),
        W::I32Const(0),
        W::LocalGet(length),
        W::ArrayCopy {
            array_type_index_dst: trace_array,
            array_type_index_src: array_storage,
        },
        W::LocalGet(copy),
        W::End,
        W::End,
    ]);
    write_member(value, linker, code);

    let mut value = vec![
        W::LocalGet(flags),
        W::I32Const(exceptions::SUPPRESSION_DISABLED),
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
        null,
        W::Else,
    ];
    field(class, exceptions::SUPPRESSED_FIELD, 1, &mut value);
    value.push(W::LocalSet(suppressed));
    let empty_list = if linker.classes.target_release() < 9 {
        linker.object_output_graph(Helper::EmptySuppressed)
    } else {
        let collections = Builtin::Collections(Collection::Collections);
        linker.call(
            class,
            &MethodRef {
                class: collections.name().into(),
                name: "emptyList".into(),
                descriptor: "()Ljava/util/List;".into(),
            },
            false,
        )?
    };
    value.extend([
        W::LocalGet(suppressed),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(empty_list),
        W::Else,
    ]);
    list_value(suppressed, linker, &mut value)?;
    value.extend([W::End, W::End]);
    write_member(value, linker, code);
    tag(stream, TC_ENDBLOCKDATA, linker, code)?;
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

pub(super) fn empty_suppressed<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let wrapper = linker.builtin_instance(Builtin::Collections(Collection::UnmodifiableList));
    let result = Value::Ref(wrapper);
    let cache = linker.global(result);
    let mut code = vec![W::GlobalGet(cache), W::RefIsNull, W::If(BlockType::Empty)];
    list_value(0, linker, &mut code)?;
    code.extend([
        W::StructNew(wrapper),
        W::GlobalSet(cache),
        W::End,
        W::GlobalGet(cache),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![],
            result: Some(result),
        },
        Body::new([PAYLOAD], code),
    ))
}

fn list_value<R: Read + Seek>(
    data: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let list = linker.builtin_instance(Builtin::Collections(Collection::ArrayList));
    let storage = linker.classes.load(OBJECTS)?;
    let array_storage = linker.classes.reference_array().expect("array storage");
    code.extend([
        W::I32Const(0),
        W::LocalGet(data),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::ArrayNewFixed {
            array_type_index: storage,
            array_size: 0,
        },
        W::LocalTee(data),
        W::Else,
        W::LocalGet(data),
        W::End,
        W::LocalGet(data),
        cast(array_storage),
        W::ArrayLen,
        W::StructNew(list),
    ]);
    Ok(())
}

fn write_member<R: Read + Seek>(
    value: impl IntoIterator<Item = W<'static>>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(0));
    code.extend(value);
    code.extend([
        W::I32Const(0),
        W::Call(linker.object_output_graph(Helper::Value)),
    ]);
}

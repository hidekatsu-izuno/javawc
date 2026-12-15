//! JDK 24+ default serialization handles use the overridable named-field API.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    concat, constant_dynamic,
    language::method_handle::direct,
    reflection::Type,
    resource::{object_output::graph::persistent_fields::bound, serialization as ser},
};

pub(super) fn handle<R: Read + Seek>(
    owner: u32,
    read: bool,
    l: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let file = l
        .classes
        .file(owner)
        .context("missing serialization class")?;
    let persistent = ser::persistent::declaration(&file).is_some();
    let fields = ser::ordered_fields(&file.fields, persistent);
    let stream = if read {
        Builtin::ObjectInputStream
    } else {
        Builtin::ObjectOutputStream
    };
    let stream_id = l.classes.load_builtin(stream);
    let ty = l.handle_method_type(
        owner,
        &[Type::Reference(owner), Type::Reference(stream_id)],
        Type::Primitive(Primitive::Void),
    )?;
    let array = l.classes.load("[Ljava/lang/Object;")?;
    // Adapter local zero holds the erased argument array.
    let (obj, io, values, metadata, member, tmp) = (1, 2, 3, 4, 5, 6);
    let mut locals = vec![PAYLOAD; 6];
    let mut c = vec![];
    for (index, local, class) in [(0, obj, owner), (1, io, stream_id)] {
        c.extend([
            W::LocalGet(0),
            cast(array),
            W::I32Const(index),
            W::ArrayGet(array),
        ]);
        l.checked_cast(class, tmp, &mut c);
        c.push(W::LocalSet(local));
        nonnull(local, l, &mut c);
    }
    code.push(W::Call(l.initialize(owner)));
    if persistent {
        let factory = l.serialization_factory(ser::Target::Linked(owner));
        let descriptor = l.builtin_instance(ser::DESCRIPTOR);
        let field_array = l.classes.load(ser::FIELD_ARRAY)?;
        code.extend([W::LocalGet(1), W::Call(factory), W::LocalSet(3)]);
        for f in &fields {
            bound(3, 4, f, l, code)?;
            code.extend([W::LocalGet(5), W::I32Add, W::LocalSet(5)]);
        }
        field(descriptor, ser::MEMBERS, 3, code);
        code.extend([
            cast(field_array),
            W::ArrayLen,
            W::LocalGet(5),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
        c.extend([
            W::Call(l.class_mirror(owner).1),
            W::Call(factory),
            W::LocalSet(metadata),
        ]);
    }
    let (method, descriptor, field_class) = if read {
        (
            "readFields",
            "()Ljava/io/ObjectInputStream$GetField;",
            ser::Class::GetField,
        )
    } else {
        (
            "putFields",
            "()Ljava/io/ObjectOutputStream$PutField;",
            ser::Class::PutField,
        )
    };
    c.extend([
        W::LocalGet(io),
        W::Call(virtual_call(stream, method, descriptor, l)?),
        W::LocalSet(values),
    ]);
    // Delay committing any reads until all GetField calls and casts succeed.
    let mut commit = Vec::new();
    for f in fields {
        let slot = l.constant_field(
            owner,
            &FieldRef {
                class: file.name.clone(),
                name: f.name.clone(),
                descriptor: f.descriptor.clone(),
            },
            false,
        )?;
        let desc = if slot.kind.is_reference() {
            "Ljava/lang/Object;"
        } else {
            &f.descriptor
        };
        if persistent {
            bound(metadata, member, f, l, &mut c)?;
            c.push(W::If(BlockType::Empty));
        }
        nonnull(values, l, &mut c);
        c.extend([W::LocalGet(values), W::Call(concat::word(&f.name, l))]);
        let api = Builtin::Serialization(field_class);
        if read {
            let local = 1 + locals.len() as u32;
            locals.push(slot.kind.wasm());
            c.extend([
                constant_dynamic::zero(slot.kind),
                W::Call(virtual_call(
                    api,
                    "get",
                    &format!("(Ljava/lang/String;{desc}){desc}"),
                    l,
                )?),
            ]);
            if let Value::Ref(class) = slot.kind {
                l.checked_cast(class, tmp, &mut c);
            }
            c.push(W::LocalSet(local));
            if persistent {
                bound(metadata, member, f, l, &mut commit)?;
                commit.push(W::If(BlockType::Empty));
            }
            commit.extend([
                W::LocalGet(obj),
                cast(owner),
                W::LocalGet(local),
                W::StructSet {
                    struct_type_index: owner,
                    field_index: slot.index,
                },
            ]);
            if persistent {
                commit.push(W::End);
            }
        } else {
            c.extend([
                W::LocalGet(obj),
                cast(owner),
                W::StructGet {
                    struct_type_index: owner,
                    field_index: slot.index,
                },
                W::Call(virtual_call(
                    api,
                    "put",
                    &format!("(Ljava/lang/String;{desc})V"),
                    l,
                )?),
            ]);
        }
        if persistent {
            c.push(W::End);
        }
    }
    c.extend(commit);
    if !read {
        c.extend([
            W::LocalGet(io),
            W::Call(virtual_call(stream, "writeFields", "()V", l)?),
        ]);
    }
    c.extend([W::RefNull(NULL_REF), W::End]);
    direct::synthetic(ty, owner, Body::new(locals, c), l, code);
    Ok(())
}

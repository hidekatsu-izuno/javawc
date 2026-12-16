//! Serialization bypasses the constructors of serializable subclasses.
use super::*;
use crate::java::classfile::PROTECTED;
use crate::wasm::bytecode::{
    classes::{OBJECT, package},
    reflection::{
        Kind,
        class_lookup::{self, Row, Table},
        method_object_with_id,
    },
};

fn accessible(ctor: u32, local: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(local),
        cast(ctor),
        W::I32Const(1),
        W::StructSet {
            struct_type_index: ctor,
            field_index: ACCESSIBLE,
        },
        W::LocalGet(local),
        W::Return,
    ]);
}

pub(super) fn emit<R: Read + Seek>(
    explicit: bool,
    l: &mut Linker<R>,
    mut c: Vec<W<'static>>,
) -> Result<Body> {
    nonnull(1, l, &mut c);
    let ctor = l.builtin_instance(Builtin::ReflectConstructor);
    let serial = l.classes.load_builtin(Builtin::Serializable);
    let temp = if explicit { 3 } else { 2 };
    if explicit {
        nonnull(2, l, &mut c);
        c.extend([
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::ReflectConstructor,
                "getDeclaringClass",
                "()Ljava/lang/Class;",
                l,
            )?),
            W::LocalGet(1),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        accessible(ctor, 2, &mut c);
        c.push(W::End);
    }
    // Each row holds one implicit adapter or pairs of original and adapted
    // constructors. Keep the declaration order for Constructor.equals.
    let mut rows = vec![Vec::new(); l.classes.count() as usize];
    for target in 0..l.classes.count() {
        if target != OBJECT && l.classes.file(target).is_none()
            || l.classes.access(target) & INTERFACE != 0
        {
            continue;
        }
        let mut owner = target;
        let mut choices = Vec::new();
        loop {
            let constructors = l.reflected_declarations(owner, Kind::Constructor);
            let same_package =
                |child| package(l.classes.name(child)) == package(l.classes.name(owner));
            if explicit {
                if owner != target {
                    choices.extend(constructors.into_iter().map(|(_, m)| (owner, m)));
                }
            } else if !l.classes.is_assignable(owner, serial) {
                if let Some((_, m)) = constructors.into_iter().find(|(access, m)| {
                    m.descriptor == "()V"
                        && access & PRIVATE == 0
                        && (access & (PUBLIC | PROTECTED) != 0 || same_package(target))
                }) {
                    choices.push((owner, m));
                }
                break;
            }
            let Some(parent) = l.classes.parent(owner) else {
                break;
            };
            if !explicit && parent != OBJECT {
                let same = package(l.classes.name(owner)) == package(l.classes.name(parent));
                if !l
                    .reflected_declarations(parent, Kind::Constructor)
                    .iter()
                    .any(|(flags, _)| {
                        flags & (PUBLIC | PROTECTED) != 0 || same && flags & PRIVATE == 0
                    })
                {
                    break;
                }
            }
            owner = parent;
        }
        let row = &mut rows[target as usize];
        for (owner, method) in choices {
            let (original, adapter) = l.serialization_constructor(owner, &method, target)?;
            if explicit {
                row.push(original);
            }
            row.push(adapter);
        }
    }

    let factory = l.linked_member_factory(Kind::Constructor);
    let mirror = l.classes.load_builtin(Builtin::Class);
    if let Some(index) = l.reflection_class_index() {
        c.extend([W::LocalGet(1), W::Call(index)]);
    } else {
        field(mirror, CLASS_ID, 1, &mut c);
    }
    let class = temp + 1;
    let row = Row {
        table: temp,
        start: temp + 2,
        end: temp + 3,
    };
    let id = temp + 4;
    c.push(W::LocalSet(class));
    // Resolving constructor parameter types can load additional classes.
    // Give those classes empty rows before freezing the table bounds.
    l.classes.load("[I")?;
    let mut rows = rows.into_iter();
    let words = class_lookup::owner_rows(l.classes.count(), |_| rows.next().unwrap_or_default());
    let table = Table::prepare(words, l)?;
    table.open_row(class, &row, &mut c);
    row.open_loop(&mut c);
    if explicit {
        table.word(temp, [W::LocalGet(row.start)], &mut c);
        c.extend([
            W::LocalSet(id),
            W::LocalGet(row.start),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(row.start),
            W::LocalGet(2),
        ]);
        method_object_with_id(Kind::Constructor, ctor, W::LocalGet(id), factory, &mut c);
        c.extend([
            W::Call(virtual_call(
                Builtin::ReflectConstructor,
                "equals",
                "(Ljava/lang/Object;)Z",
                l,
            )?),
            W::If(BlockType::Empty),
        ]);
    }
    table.word(temp, [W::LocalGet(row.start)], &mut c);
    c.push(W::LocalSet(id));
    method_object_with_id(Kind::Constructor, ctor, W::LocalGet(id), factory, &mut c);
    c.push(W::LocalSet(temp));
    accessible(ctor, temp, &mut c);
    if explicit {
        c.push(W::End);
    }
    row.close_loop(&mut c);
    c.extend([W::End, W::RefNull(NULL_REF), W::End]);
    Ok(Body::new(
        [
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            ValType::I32,
            ValType::I32,
        ],
        c,
    ))
}

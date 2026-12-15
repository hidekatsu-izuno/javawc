//! Serialization bypasses the constructors of serializable subclasses.
use super::*;
use crate::java::classfile::PROTECTED;
use crate::wasm::bytecode::{
    classes::{OBJECT, package},
    reflection::Kind,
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
        if choices.is_empty() {
            continue;
        }
        c.extend([
            W::LocalGet(1),
            W::Call(l.class_mirror(target).1),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        for (owner, method) in choices {
            if explicit {
                c.push(W::LocalGet(2));
            }
            let original = l.injection_member(owner, &method, &mut c)?;
            if explicit {
                c.extend([
                    W::Call(virtual_call(
                        Builtin::ReflectConstructor,
                        "equals",
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                    W::If(BlockType::Empty),
                ]);
            } else {
                c.push(W::Drop);
            }
            l.serialization_constructor(original, target, &mut c);
            c.push(W::LocalSet(temp));
            accessible(ctor, temp, &mut c);
            if explicit {
                c.push(W::End);
            }
        }
        c.push(W::End);
    }
    c.extend([W::RefNull(NULL_REF), W::End]);
    Ok(Body::new([PAYLOAD], c))
}

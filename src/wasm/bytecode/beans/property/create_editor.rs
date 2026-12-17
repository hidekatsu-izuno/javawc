//! PropertyDescriptor chooses a public (Object) constructor when available.
//! Failure to invoke that constructor must not trigger a second construction.
use super::*;
use crate::wasm::bytecode::exceptions;

pub(super) fn emit<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut candidates = manager::retain_editors(l)?;
    candidates.push(
        l.classes
            .load_builtin(Builtin::Beans(PropertyEditorSupport)),
    );
    let editor = l.classes.load_builtin(Builtin::Beans(PropertyEditor));
    let exception = l.classes.load_builtin(Builtin::Exception);
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(
            PROPERTY,
            "getPropertyEditorClass",
            GET_CLASS,
            l,
        )?),
        W::LocalTee(2),
        W::RefIsNull,
        W::BrIf(0),
        W::Call(l.class_mirror(editor).1),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            l,
        )?),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    // Only a public constructor taking exactly Object participates. Resolve
    // those targets once instead of retaining every reflective constructor.
    let caller = l.classes.load_builtin(PROPERTY);
    for ty in candidates {
        if l.classes.access(ty) & PUBLIC == 0 {
            continue;
        }
        if let Some(file) = l.classes.file(ty) {
            if !file
                .methods
                .iter()
                .any(|m| m.name == "<init>" && m.descriptor == SET_OBJECT && m.access & PUBLIC != 0)
            {
                continue;
            }
        }
        let target = MethodRef {
            class: l.classes.name(ty).to_owned(),
            name: "<init>".into(),
            descriptor: SET_OBJECT.into(),
        };
        let Some(init) = l.construct(caller, &target, ty, ty)? else {
            continue;
        };
        c.extend([
            W::LocalGet(2),
            W::Call(l.class_mirror(ty).1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::Call(l.initialize(ty)),
            l.new_object(ty),
            W::LocalTee(3),
            W::LocalGet(1),
            W::Call(init),
            W::LocalGet(3),
            W::Return,
            W::End,
        ]);
    }
    c.extend([
        W::End,
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::Class, "newInstance", GET_OBJECT, l)?),
        W::Return,
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(3),
        W::RefTestNonNull(HeapType::Concrete(exception)),
        W::BrIf(0),
        W::LocalGet(3),
        W::Throw(exceptions::TAG),
        W::End,
        W::RefNull(NULL_REF),
    ]);
    Ok(vec![PAYLOAD; 2])
}

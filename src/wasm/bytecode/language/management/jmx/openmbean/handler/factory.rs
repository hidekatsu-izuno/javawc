//! Bind application-defined CompositeData reconstruction methods without
//! enabling reflective invocation of every static method in the archive.
use super::*;
use crate::java::classfile::{BRIDGE, STATIC};
use crate::wasm::bytecode::link::{NULL_REF, native_type_name};

const PARAMETERS: &str = "(Ljavax/management/openmbean/CompositeData;)";

pub(super) fn emit<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    // Only inspect linked layouts. Loading every dependency to look for a
    // factory would retain unrelated classes even for a single MXBean getter.
    let invalid = Builtin::by_name("java/io/InvalidObjectException").unwrap();
    // Index each declaration only once. Class.getMethod searches the nearest
    // superclass first, but static interface methods are never inherited.
    let mut declarations = std::collections::BTreeMap::new();
    let count = l.classes.count();
    for owner in 0..count {
        let Some(file) = l.classes.file(owner) else {
            continue;
        };
        if file.access & PUBLIC == 0 || l.classes.name(owner) != file.name {
            continue;
        }
        let Some(method) = file.methods.iter().find(|m| {
            m.access & (PUBLIC | BRIDGE) == PUBLIC
                && m.name == "from"
                && m.descriptor.starts_with(PARAMETERS)
        }) else {
            continue;
        };
        declarations.insert(
            owner,
            (
                method.access,
                MethodRef {
                    class: file.name.clone(),
                    name: method.name.clone(),
                    descriptor: method.descriptor.clone(),
                },
            ),
        );
    }
    if declarations.is_empty() {
        return Ok(());
    }
    for owner in 0..count {
        let Some(file) = l.classes.file(owner) else {
            continue;
        };
        if file.access & PUBLIC == 0 || l.classes.name(owner) != file.name {
            continue;
        }
        let Some((declaring, (access, method))) = l
            .classes
            .ancestors(owner)
            .find_map(|parent| declarations.get(&parent).map(|entry| (parent, entry)))
        else {
            continue;
        };
        let mut result = &method.descriptor[PARAMETERS.len()..];
        let target = l.classes.binary_name(owner);
        let message = if access & STATIC == 0 {
            Some("Method from(CompositeData) is not static".to_string())
        } else if result != format!("L{};", file.name) {
            Some(format!(
                "Method from(CompositeData) returns {} not {target}",
                native_type_name(&mut result)?
            ))
        } else {
            None
        };
        c.extend([LocalGet(PROP), Call(l.class_mirror(owner).1), RefEq, If(E)]);
        if let Some(message) = message {
            exceptions::throw_new_with_message(l.exception(invalid), Call(word(&message, l)), c);
            c.push(End);
            continue;
        }
        let invoke = l.call(id, method, l.classes.is_interface(declaring))?;
        c.extend([Call(l.initialize(declaring)), LocalGet(NAME)]);
        let data = l.classes.load_builtin(INFO);
        l.checked_cast(data, OTHER, c);
        c.push(LocalSet(NAME));
        exceptions::open_catch(c);
        c.extend([LocalGet(NAME), Call(invoke), Return]);
        exceptions::close_catch(c);
        c.push(LocalSet(OTHER));
        // Method.invoke wraps the target's failure before JMX wraps it again.
        c.extend(exceptions::new_throwable(
            l.exception(Builtin::InvocationTargetException),
            LocalGet(OTHER),
            RefNull(NULL_REF),
            true,
        ));
        c.push(LocalSet(OTHER));
        c.extend(exceptions::new_throwable(
            l.exception(invalid),
            LocalGet(OTHER),
            Call(word("Failed to invoke from(CompositeData)", l)),
            true,
        ));
        c.extend([Throw(TAG), End]);
    }
    Ok(())
}

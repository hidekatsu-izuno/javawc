//! Build-time synthetic bean and observer declarations cross the temporary store as
//! names and scalar values. Creators, disposers and observers read Parameters in the WAR.
use super::*;
use crate::wasm::{archive_runtime::Import, bytecode::standard};

pub(super) fn emit<R: Read + Seek>(
    Method(owner, name, descriptor): Method,
    class: u32,
    l: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let c = &mut code;
    if matches!(owner, SyntheticEventContext | SyntheticEventMetadata) {
        let slot = match (owner, name) {
            (SyntheticEventContext, "getEvent") | (SyntheticEventMetadata, "getType") => 0,
            (SyntheticEventContext, "getMetadata") | (SyntheticEventMetadata, "getQualifiers") => 1,
            (SyntheticEventMetadata, "getInjectionPoint") => {
                c.push(W::RefNull(crate::wasm::bytecode::link::NULL_REF));
                field(class, 2, 0, c);
                c.extend([W::Call(l.event_point_lookup()), W::End]);
                return Ok(Body::new([], code));
            }
            _ => anyhow::bail!("unsupported CDI event method {name}{descriptor}"),
        };
        field(class, slot, 0, c);
        c.push(W::End);
        return Ok(Body::new([], code));
    }
    if owner == Parameters {
        let map = Builtin::by_name("java/util/Map").unwrap();
        // Weld returns the caller's fallback as-is. Only stored values are
        // checked against the requested class.
        if descriptor.starts_with("(Ljava/lang/String;Ljava/lang/Class;Ljava/lang/Object;)") {
            field(class, 0, 0, c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    map,
                    "containsKey",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
                W::I32Eqz,
                W::If(E),
                W::LocalGet(3),
                W::Return,
                W::End,
            ]);
        }
        nonnull(2, l, c);
        c.push(W::LocalGet(2));
        field(class, 0, 0, c);
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(
                map,
                "get",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            W::Call(virtual_call(
                Builtin::Class,
                "cast",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?),
            W::End,
        ]);
        return Ok(Body::new([], code));
    }

    // Match the build-store cdi-synthetic protocol. The Java overload
    // matters here, notably for type, qualifier and withParam.
    let params = descriptor.split_once(')').unwrap().0;
    let op = match (name, params) {
        ("addBean", "(Ljava/lang/Class;") => 0,
        ("type", "(Ljava/lang/Class;") => 1,
        ("qualifier", "(Ljava/lang/Class;") => 2,
        ("scope", "(Ljava/lang/Class;") => 3,
        ("createWith", "(Ljava/lang/Class;") => 4,
        ("name", "(Ljava/lang/String;") => 5,
        ("priority", "(I") => 6,
        ("alternative", "(Z") => 7,
        ("withParam", "(Ljava/lang/String;Ljava/lang/String;") => 9,
        ("disposeWith", "(Ljava/lang/Class;") => 10,
        ("withParam", "(Ljava/lang/String;Z") => 11,
        ("withParam", "(Ljava/lang/String;I") => 12,
        ("withParam", "(Ljava/lang/String;Ljava/lang/Class;") => 13,
        ("withParam", "(Ljava/lang/String;J") => 14,
        ("withParam", "(Ljava/lang/String;D") => 15,
        ("addObserver", "(Ljava/lang/Class;") => 16,
        ("declaringClass", "(Ljava/lang/Class;") => 17,
        ("async", "(Z") => 18,
        ("observeWith", "(Ljava/lang/Class;") => 19,
        ("transactionPhase", "(Ljakarta/enterprise/event/TransactionPhase;") => 20,
        _ => anyhow::bail!("unsupported CDI @Synthesis method {name}{descriptor}"),
    };
    let chars = l.classes.load("[C")?;
    let synthetic = l.import(Import::CdiSynthetic);
    // Validate both references before staging a key in the build store.
    if !matches!(op, 6 | 7 | 18) {
        nonnull(1, l, c);
    }
    if matches!(op, 9 | 13) {
        nonnull(2, l, c);
    }
    if owner == SyntheticComponents {
        c.push(W::I32Const(-1));
    } else {
        field(class, 0, 0, c);
    }
    let value = if name == "withParam" {
        // Submit the key first. The returned handle binds the next value
        // to this builder even when an extension uses multiple builders.
        c.push(W::I32Const(8));
        c.extend(standard::text(1, l.runtime_string(), chars));
        c.extend([W::I32Const(0), W::Call(synthetic)]);
        2
    } else {
        1
    };
    c.push(W::I32Const(op));
    match op {
        14 | 15 => {
            c.push(W::LocalGet(value));
            if op == 15 {
                c.push(W::I64ReinterpretF64);
            }
            c.push(W::Call(l.import(Import::CdiSyntheticWide)));
        }
        6 | 7 | 11 | 12 | 18 => c.extend([
            W::I32Const(0),
            W::ArrayNewDefault(chars),
            W::LocalGet(value),
            W::Call(synthetic),
        ]),
        _ => {
            c.push(W::LocalGet(value));
            if params.ends_with("Ljava/lang/Class;") {
                c.push(W::Call(virtual_call(
                    Builtin::Class,
                    "getName",
                    "()Ljava/lang/String;",
                    l,
                )?));
            } else if op == 20 {
                c.push(W::Call(virtual_call(
                    Builtin::Enum,
                    "name",
                    "()Ljava/lang/String;",
                    l,
                )?));
            }
            c.extend(standard::backing(l.runtime_string(), chars));
            c.extend([W::I32Const(0), W::Call(synthetic)]);
        }
    }
    if owner == SyntheticComponents {
        let builder = if op == 16 {
            // The extension is the default declaring class until overridden.
            c.push(W::I32Const(17));
            field(class, 0, 0, c);
            c.extend(standard::backing(l.runtime_string(), chars));
            c.extend([W::I32Const(0), W::Call(synthetic)]);
            SyntheticObserverBuilder
        } else {
            SyntheticBeanBuilder
        };
        c.push(W::StructNew(l.builtin_instance(B(builder))));
    } else {
        c.extend([W::Drop, W::LocalGet(0)]);
    }
    c.push(W::End);
    Ok(Body::new([], code))
}

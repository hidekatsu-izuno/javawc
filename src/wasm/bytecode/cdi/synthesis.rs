//! Build-time synthetic bean and observer declarations cross the temporary store as
//! names and typed values. Creators, disposers and observers read Parameters in the WAR.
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
        ("withParam", "(Ljava/lang/String;Ljava/lang/Enum;") => 24,
        (
            "withParam",
            "(Ljava/lang/String;[Z"
            | "(Ljava/lang/String;[I"
            | "(Ljava/lang/String;[J"
            | "(Ljava/lang/String;[D"
            | "(Ljava/lang/String;[Ljava/lang/String;"
            | "(Ljava/lang/String;[Ljava/lang/Class;"
            | "(Ljava/lang/String;[Ljava/lang/Enum;",
        ) => 21,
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
    if matches!(op, 9 | 13 | 21 | 24) {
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
    if op == 21 {
        let descriptor = params.strip_prefix("(Ljava/lang/String;").unwrap();
        array_parameter(descriptor, synthetic, chars, l, c)?;
        return Ok(Body::new([I, I, PAYLOAD], code));
    }
    if op == 24 {
        enum_parameter(value, synthetic, chars, l, c)?;
        c.extend([W::Drop, W::LocalGet(0), W::End]);
        return Ok(Body::new([], code));
    }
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

// Leave the builder handle on the stack. Constant-specific subclasses and
// overridden toString methods must not change the identity of the constant.
fn enum_parameter<R: Read + Seek>(
    value: u32,
    synthetic: u32,
    chars: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::I32Const(24),
        W::LocalGet(value),
        W::Call(virtual_call(
            Builtin::Enum,
            "getDeclaringClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Class,
            "getName",
            "()Ljava/lang/String;",
            l,
        )?),
    ]);
    c.extend(standard::backing(l.runtime_string(), chars));
    c.extend([
        W::I32Const(0),
        W::Call(synthetic),
        W::I32Const(25),
        W::LocalGet(value),
        W::Call(virtual_call(
            Builtin::Enum,
            "name",
            "()Ljava/lang/String;",
            l,
        )?),
    ]);
    c.extend(standard::backing(l.runtime_string(), chars));
    c.extend([W::I32Const(0), W::Call(synthetic)]);
    Ok(())
}

// Run only in the extension store. Reuse scalar operations for each element
// and preserve the real array class, including an empty concrete enum array.
fn array_parameter<R: Read + Seek>(
    descriptor: &str,
    synthetic: u32,
    chars: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    const HANDLE: u32 = 3;
    const INDEX: u32 = 4;
    const ITEM: u32 = 5;
    let array = l.classes.load(descriptor)?;
    let heap = if descriptor.starts_with("[L") {
        l.classes.reference_array().unwrap()
    } else {
        array
    };
    c.extend([
        W::I32Const(21),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Class,
            "getName",
            "()Ljava/lang/String;",
            l,
        )?),
    ]);
    c.extend(standard::backing(l.runtime_string(), chars));
    c.extend([
        W::I32Const(0),
        W::Call(synthetic),
        W::LocalSet(HANDLE),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(INDEX),
        W::LocalGet(2),
        cast(heap),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(HANDLE),
    ]);
    let load = [W::LocalGet(2), cast(heap), W::LocalGet(INDEX)];
    match descriptor {
        "[Z" | "[I" => {
            c.extend([
                W::I32Const(if descriptor == "[Z" { 11 } else { 12 }),
                W::I32Const(0),
                W::ArrayNewDefault(chars),
            ]);
            c.extend(load);
            c.push(if descriptor == "[Z" {
                W::ArrayGetU(heap)
            } else {
                W::ArrayGet(heap)
            });
            c.push(W::Call(synthetic));
        }
        "[J" | "[D" => {
            c.push(W::I32Const(if descriptor == "[J" { 14 } else { 15 }));
            c.extend(load);
            c.push(W::ArrayGet(heap));
            if descriptor == "[D" {
                c.push(W::I64ReinterpretF64);
            }
            c.push(W::Call(l.import(Import::CdiSyntheticWide)));
        }
        _ => {
            c.push(W::Drop);
            c.extend(load);
            c.extend([
                W::ArrayGet(heap),
                W::LocalTee(ITEM),
                W::RefIsNull,
                W::If(BlockType::Result(I)),
                W::LocalGet(HANDLE),
                W::I32Const(23),
                W::I32Const(0),
                W::ArrayNewDefault(chars),
                W::I32Const(0),
                W::Call(synthetic),
                W::Else,
                W::LocalGet(HANDLE),
            ]);
            if descriptor == "[Ljava/lang/Enum;" {
                enum_parameter(ITEM, synthetic, chars, l, c)?;
            } else {
                let class = descriptor == "[Ljava/lang/Class;";
                c.extend([W::I32Const(if class { 13 } else { 9 }), W::LocalGet(ITEM)]);
                if class {
                    c.push(W::Call(virtual_call(
                        Builtin::Class,
                        "getName",
                        "()Ljava/lang/String;",
                        l,
                    )?));
                }
                c.extend(standard::backing(l.runtime_string(), chars));
                c.extend([W::I32Const(0), W::Call(synthetic)]);
            }
            c.push(W::End);
        }
    }
    c.extend([
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(HANDLE),
        W::I32Const(22),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(0),
        W::Call(synthetic),
        W::Drop,
        W::LocalGet(0),
        W::End,
    ]);
    Ok(())
}

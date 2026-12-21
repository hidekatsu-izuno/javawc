//! Client entity and negotiated representation values.
use super::*;
const ANNOTATIONS: &str = "[Ljava/lang/annotation/Annotation;";
const VARIANT_CTOR: &str = "(Ljakarta/ws/rs/core/MediaType;Ljava/util/Locale;Ljava/lang/String;)V";

fn factory<R: Read + Seek>(
    name: &str,
    desc: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let temp = desc.split_once(')').unwrap().0.matches(';').count() as u32;
    if name == "form" && desc.contains("MultivaluedMap;") {
        let (form, init) = constructor(
            id,
            builtin("jakarta/ws/rs/core/Form"),
            "(Ljakarta/ws/rs/core/MultivaluedMap;)V",
            l,
        )?;
        c.extend([
            StructNewDefault(form),
            LocalTee(temp),
            LocalGet(0),
            Call(init),
            LocalGet(temp),
        ]);
    } else {
        c.push(LocalGet(0));
    }
    if desc.contains("core/Variant;") {
        c.push(LocalGet(1));
    } else {
        let (variant, init) = constructor(id, builtin(VARIANT), VARIANT_CTOR, l)?;
        c.extend([StructNewDefault(variant), LocalTee(temp)]);
        if name == "entity" {
            c.push(LocalGet(1));
            if desc.contains("Ljava/lang/String;") {
                c.push(Call(static_call(
                    id,
                    builtin(MEDIA),
                    "valueOf",
                    "(Ljava/lang/String;)Ljakarta/ws/rs/core/MediaType;",
                    l,
                )?));
            }
        } else {
            let key = match name {
                "form" => "APPLICATION_FORM_URLENCODED_TYPE",
                "text" => "TEXT_PLAIN_TYPE",
                "xml" => "APPLICATION_XML_TYPE",
                "xhtml" => "APPLICATION_XHTML_XML_TYPE",
                "json" => "APPLICATION_JSON_TYPE",
                "html" => "TEXT_HTML_TYPE",
                _ => anyhow::bail!("unexpected Entity factory {name}"),
            };
            let slot = l.object_constant(builtin(MEDIA), key);
            c.extend([Call(l.initialize(slot.owner)), GlobalGet(slot.index)]);
        }
        c.extend([NULL, NULL, Call(init), LocalGet(temp)]);
    }
    c.push(if desc.contains(ANNOTATIONS) {
        LocalGet(2)
    } else {
        NULL
    });
    c.push(StructNew(l.builtin_instance(builtin(ENTITY))));
    Ok(vec![PAYLOAD])
}

fn variant<R: Read + Seek>(
    desc: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let last = desc.matches(';').count() as u32;
    c.extend([
        LocalGet(1),
        RefIsNull,
        LocalGet(2),
        RefIsNull,
        I32And,
        LocalGet(last),
        RefIsNull,
        I32And,
        If(EMPTY),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        literal("mediaType, language, encoding all null", l),
        c,
    );
    c.push(End);
    put(id, 0, [LocalGet(1)], c);
    put(id, 2, [LocalGet(last)], c);
    if desc.contains("Ljava/util/Locale;") {
        put(id, 1, [LocalGet(2)], c);
        return Ok(vec![]);
    }
    let locale = match last {
        3 => "(Ljava/lang/String;)V",
        4 => "(Ljava/lang/String;Ljava/lang/String;)V",
        _ => "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
    };
    let (ty, init) = constructor(id, builtin("java/util/Locale"), locale, l)?;
    c.extend([
        LocalGet(2),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        StructNewDefault(ty),
        LocalTee(last + 1),
    ]);
    c.extend((2..last).map(LocalGet));
    c.push(Call(init));
    put(id, 1, [LocalGet(last + 1)], c);
    c.push(End);
    Ok(vec![PAYLOAD])
}

pub(super) fn emit<R: Read + Seek>(
    owner: &str,
    name: &str,
    desc: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let entity = owner == ENTITY;
    let order = if entity { [2, 0, 1] } else { [1, 0, 2] };
    let value =
        |index: u32, local: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>| -> Result<()> {
            if entity && index == 2 {
                c.extend([
                    LocalGet(local),
                    Call(virtual_call(
                        builtin(ENTITY),
                        "getAnnotations",
                        "()[Ljava/lang/annotation/Annotation;",
                        l,
                    )?),
                ]);
            } else {
                get(id, index, local, c);
            }
            Ok(())
        };
    match name {
        "<init>" if owner == VARIANT => return variant(desc, id, l, c),
        "<init>" => {}
        "getEntity" => get(id, 0, 0, c),
        "getVariant" => get(id, 1, 0, c),
        "getAnnotations" => {
            // A single lazily allocated zero-length array represents absent annotations.
            let array = l.classes.load(ANNOTATIONS)?;
            let slot = l.global(crate::wasm::bytecode::Value::Ref(array));
            get(id, 2, 0, c);
            c.extend([
                RefIsNull,
                If(EMPTY),
                GlobalGet(slot),
                RefIsNull,
                If(EMPTY),
                I32Const(0),
                ArrayNewDefault(array),
                GlobalSet(slot),
                End,
                GlobalGet(slot),
                Return,
                End,
            ]);
            get(id, 2, 0, c);
        }
        "getMediaType" | "getLanguage" | "getEncoding" if entity => {
            get(id, 1, 0, c);
            c.push(Call(virtual_call(builtin(VARIANT), name, desc, l)?));
        }
        "getMediaType" => get(id, 0, 0, c),
        "getLanguage" => get(id, 1, 0, c),
        "getEncoding" => get(id, 2, 0, c),
        "getLanguageString" => {
            get(id, 1, 0, c);
            c.extend([RefIsNull, If(REF), NULL, Else]);
            get(id, 1, 0, c);
            c.extend([
                Call(virtual_call(
                    builtin("java/util/Locale"),
                    "toString",
                    STR,
                    l,
                )?),
                End,
            ]);
        }
        "equals" => {
            c.extend([
                LocalGet(1),
                RefTestNonNull(HeapType::Concrete(id)),
                I32Eqz,
                If(EMPTY),
                I32Const(0),
                Return,
                End,
            ]);
            let eq = static_call(
                id,
                Builtin::Objects,
                "equals",
                "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                l,
            )?;
            for index in order {
                for local in 0..2 {
                    value(index, local, l, c)?;
                }
                c.extend([Call(eq), I32Eqz, If(EMPTY), I32Const(0), Return, End]);
            }
            c.push(I32Const(1));
        }
        "hashCode" => {
            for index in order {
                value(index, 0, l, c)?;
            }
            c.extend([
                ArrayNewFixed {
                    array_type_index: l.classes.load("[Ljava/lang/Object;")?,
                    array_size: 3,
                },
                Call(static_call(
                    id,
                    Builtin::Objects,
                    "hash",
                    "([Ljava/lang/Object;)I",
                    l,
                )?),
            ]);
        }
        "toString" => {
            let parts = if entity {
                ["Entity{entity=", ", variant=", ", annotations=", "}"]
            } else {
                ["Variant[mediaType=", ", language=", ", encoding=", "]"]
            };
            for i in 0..3 {
                c.push(literal(parts[i], l));
                if i == 2 && entity {
                    c.extend([
                        LocalGet(0),
                        Call(virtual_call(
                            builtin(ENTITY),
                            "getAnnotations",
                            "()[Ljava/lang/annotation/Annotation;",
                            l,
                        )?),
                        Call(static_call(
                            id,
                            builtin("java/util/Arrays"),
                            "toString",
                            "([Ljava/lang/Object;)Ljava/lang/String;",
                            l,
                        )?),
                    ]);
                } else {
                    get(id, i as u32, 0, c);
                    c.push(Call(static_call(
                        id,
                        Builtin::String,
                        "valueOf",
                        "(Ljava/lang/Object;)Ljava/lang/String;",
                        l,
                    )?));
                }
            }
            c.extend([literal(parts[3], l), Call(l.concatenate_strings(7))]);
        }
        "newInstance" => {
            delegate(id, l, c)?;
            c.push(Call(virtual_call(
                builtin(DELEGATE),
                "createVariantListBuilder",
                desc,
                l,
            )?));
        }
        "languages" | "encodings" | "mediaTypes" => {
            c.extend([
                Call(static_call(
                    id,
                    builtin(VARIANTS),
                    "newInstance",
                    "()Ljakarta/ws/rs/core/Variant$VariantListBuilder;",
                    l,
                )?),
                LocalTee(1),
                LocalGet(0),
                Call(virtual_call(builtin(VARIANTS), name, desc, l)?),
                Drop,
                LocalGet(1),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        _ if entity => return factory(name, desc, id, l, c),
        _ => anyhow::bail!("unexpected Variant method {name}"),
    }
    Ok(vec![])
}

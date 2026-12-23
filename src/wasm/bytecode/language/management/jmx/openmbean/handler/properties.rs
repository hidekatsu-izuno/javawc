//! Shared getter lookup for named constructors and bean-style reconstruction.
use super::*;
use crate::java::classfile::{BRIDGE, ClassFile, STATIC, signatures};
use crate::wasm::bytecode::{Value, boxing, link::NULL_REF, read_value};
use std::collections::{BTreeMap, BTreeSet};

// Only return types of linked public methods can enter the MXBean
// conversion helper. Include nested element types without loading classes.
pub(super) fn return_types<R: Read + Seek>(l: &Linker<R>) -> BTreeSet<u32> {
    use signatures::{Argument, Type};
    fn visit<R: Read + Seek>(ty: &Type, l: &Linker<R>, out: &mut BTreeSet<u32>) {
        match ty {
            Type::Array(inner) => visit(inner, l, out),
            Type::Class {
                name, arguments, ..
            } => {
                if let Some(id) = l.classes.loaded(name) {
                    out.insert(id);
                }
                for arg in arguments {
                    match arg {
                        Argument::Exact(t) | Argument::Extends(t) | Argument::Super(t) => {
                            visit(t, l, out)
                        }
                        Argument::Any => {}
                    }
                }
            }
            _ => {}
        }
    }
    let mut result = BTreeSet::new();
    for id in 0..l.classes.count() {
        let Some(file) = l.classes.file(id) else {
            continue;
        };
        for m in &file.methods {
            if m.access & PUBLIC == 0 {
                continue;
            }
            if let Some((_, ret)) = m.descriptor.split_once(')')
                && let Some(name) = ret
                    .trim_start_matches('[')
                    .strip_prefix('L')
                    .and_then(|s| s.strip_suffix(';'))
                && let Some(owner) = l.classes.loaded(name)
            {
                result.insert(owner);
            }
            if let Some(signature) = m.signature.as_deref().and_then(signatures::method) {
                visit(&signature.result, l, &mut result);
            }
        }
    }
    result
}

pub(super) fn hierarchy<R: Read + Seek>(owner: u32, l: &Linker<R>) -> Vec<std::rc::Rc<ClassFile>> {
    l.classes
        .ancestors(owner)
        .chain(l.classes.superinterfaces(owner).iter().copied())
        .filter_map(|class| l.classes.file(class))
        .collect()
}

pub(super) struct Property {
    pub descriptor: String,
    pub generic: Option<signatures::Type>,
    setter: String,
}

pub(super) type Properties = BTreeMap<String, Property>;

pub(super) fn getters(hierarchy: &[std::rc::Rc<ClassFile>]) -> Properties {
    let mut result = Properties::new();
    for file in hierarchy {
        for m in &file.methods {
            if m.access & (PUBLIC | STATIC | BRIDGE) != PUBLIC || m.name == "getClass" {
                continue;
            }
            let Some(desc) = m.descriptor.strip_prefix("()").filter(|&s| s != "V") else {
                continue;
            };
            let Some(suffix) = m
                .name
                .strip_prefix("get")
                .or_else(|| m.name.strip_prefix("is").filter(|_| desc == "Z"))
            else {
                continue;
            };
            let mut chars = suffix.chars();
            let Some(first) = chars.next() else { continue };
            let key = if chars.clone().next().is_some_and(char::is_uppercase) {
                suffix.to_owned()
            } else {
                format!("{}{}", first.to_lowercase(), chars.as_str())
            };
            result.entry(key).or_insert_with(|| Property {
                descriptor: desc.into(),
                generic: m
                    .signature
                    .as_deref()
                    .and_then(signatures::method)
                    .map(|s| s.result),
                setter: format!("set{suffix}"),
            });
        }
    }
    result
}

// Convert a single item, leaving its argument on the operand stack.
pub(super) fn argument<R: Read + Seek>(
    owner: u32,
    descriptor: &mut &str,
    generic: Option<&signatures::Type>,
    error: &str,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Option<u32>> {
    let tag = descriptor.as_bytes()[0];
    match read_value(descriptor, &mut |name| l.classes.load(name))? {
        Value::Ref(ty) => {
            if let Some(generic) = generic {
                let mut plan = std::mem::take(&mut l.generic_queries);
                let result = plan.site_type(generic, owner, None, l);
                l.generic_queries = plan;
                match result {
                    Ok(code) => c.extend(code),
                    Err(error) => c.extend(
                        crate::wasm::bytecode::reflection::generic::Plan::site_error(
                            error, OTHER, l,
                        )?,
                    ),
                }
            } else {
                c.push(Call(l.class_mirror(ty).1));
            }
            c.push(Call(l.from_open_value_helper()));
            l.checked_cast(ty, OTHER, c);
            Ok(None)
        }
        _ => {
            let primitive = Primitive::of(tag).context("MXBean primitive argument")?;
            let wrapper = l.classes.load_builtin(Builtin::Wrapper(primitive));
            c.extend([LocalTee(OTHER), RefIsNull, If(E)]);
            let invalid = Builtin::by_name("java/io/InvalidObjectException").unwrap();
            exceptions::throw_new_with_message(l.exception(invalid), Call(word(error, l)), c);
            c.extend([End, LocalGet(OTHER)]);
            l.checked_cast(wrapper, OTHER, c);
            Ok(Some(wrapper))
        }
    }
}

pub(super) fn setters<R: Read + Seek>(
    id: u32,
    owner: u32,
    hierarchy: &[std::rc::Rc<ClassFile>],
    properties: &Properties,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let file = &hierarchy[0];
    if properties.is_empty()
        || !file
            .methods
            .iter()
            .any(|m| m.name == "<init>" && m.descriptor == "()V" && m.access & PUBLIC != 0)
    {
        return Ok(());
    }
    let mut methods = Vec::new();
    for property in properties.values() {
        let descriptor = format!("({})V", property.descriptor);
        if !hierarchy.iter().any(|f| {
            f.methods.iter().any(|m| {
                m.name == property.setter
                    && m.descriptor == descriptor
                    && m.access & (PUBLIC | STATIC) == PUBLIC
            })
        }) {
            return Ok(());
        }
        methods.push(MethodRef {
            class: file.name.clone(),
            name: property.setter.clone(),
            descriptor,
        });
    }
    let ctor = MethodRef {
        class: file.name.clone(),
        name: "<init>".into(),
        descriptor: "()V".into(),
    };
    l.reflect_allocate(owner)?;
    let Some(init) = l.construct(id, &ctor, owner, owner)? else {
        return Ok(());
    };
    let data = l.classes.load_builtin(INFO);
    let get = virtual_call(INFO, "get", "(Ljava/lang/String;)Ljava/lang/Object;", l)?;
    let contains = virtual_call(INFO, "containsKey", "(Ljava/lang/String;)Z", l)?;
    c.extend([
        LocalGet(PROP),
        Call(l.class_mirror(owner).1),
        RefEq,
        If(E),
        LocalGet(NAME),
    ]);
    l.checked_cast(data, OTHER, c);
    c.extend([LocalSet(NAME), Call(l.initialize(owner))]);
    exceptions::open_catch(c);
    c.extend([l.new_object(owner), LocalTee(OUTPUT), Call(init)]);
    // JMX invokes setters in item-name order and leaves absent items alone.
    for ((key, property), method) in properties.iter().zip(methods) {
        let invoke = l.virtual_call(id, &method, false)?.0;
        c.extend([
            LocalGet(NAME),
            Call(word(key, l)),
            Call(contains),
            If(E),
            LocalGet(NAME),
            Call(word(key, l)),
            Call(get),
        ]);
        let wrapper = argument(
            owner,
            &mut property.descriptor.as_str(),
            property.generic.as_ref(),
            "null primitive setter argument",
            l,
            c,
        )?;
        c.push(LocalSet(INPUT));
        exceptions::open_catch(c);
        c.push(LocalGet(OUTPUT));
        if let Some(wrapper) = wrapper {
            c.extend(boxing::load_value(wrapper, INPUT));
        } else {
            c.push(LocalGet(INPUT));
        }
        c.extend([Call(invoke), Br(2)]);
        exceptions::close_catch(c);
        c.push(LocalSet(OTHER));
        c.extend(exceptions::new_throwable(
            l.exception(Builtin::InvocationTargetException),
            LocalGet(OTHER),
            RefNull(NULL_REF),
            true,
        ));
        c.extend([Throw(TAG), End]);
    }
    c.extend([LocalGet(OUTPUT), Return]);
    exceptions::close_catch(c);
    c.push(LocalSet(OTHER));
    let exception = l.exception(Builtin::Exception);
    c.push(LocalGet(OTHER));
    l.type_test(exception, c);
    c.extend([
        I32Eqz,
        If(E),
        LocalGet(OTHER),
        Throw(TAG),
        End,
        LocalGet(OTHER),
        Call(virtual_call(Builtin::Throwable, "getMessage", TEXT, l)?),
        LocalSet(INPUT),
    ]);
    let invalid = Builtin::by_name("java/io/InvalidObjectException").unwrap();
    c.extend(exceptions::new_throwable(
        l.exception(invalid),
        LocalGet(OTHER),
        LocalGet(INPUT),
        true,
    ));
    c.extend([Throw(TAG), End]);
    Ok(())
}

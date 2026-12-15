//! Public constructors belong to the concrete class, even when its management
//! interface was inherited. Read descriptors without linking constructor bodies.
use super::*;
use crate::{
    java::classfile::ABSTRACT,
    wasm::bytecode::{descriptor_type_name, read_value},
};

pub(super) fn emit<R: Read + Seek>(
    contracts: &[(u32, Contract)],
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let children = l.classes.bean_subtypes(|_| {});
    let mut todo: Vec<_> = contracts
        .iter()
        .map(|(owner, _)| l.classes.name(*owner).to_owned())
        .collect();
    let mut seen = BTreeSet::new();
    let timer = builtin(Timer).name();
    let array = l.classes.load("[Ljavax/management/MBeanConstructorInfo;")?;
    c.push(W::Block(BlockType::Empty));
    while let Some(name) = todo.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        if let Some(subtypes) = children.get(&name) {
            todo.extend(subtypes.iter().cloned());
        }
        let file = l.classes.bean_file(&name);
        let descriptors: Vec<_> = if name == timer {
            Timer.constructors().collect()
        } else if let Some((bean, _)) = OPTIONAL_BEANS.iter().find(|(bean, _)| bean.name() == name)
        {
            bean.constructors().collect()
        } else if let Some(file) = file.as_ref() {
            if file.access & (ABSTRACT | INTERFACE) != 0 {
                continue;
            }
            file.methods
                .iter()
                .filter(|m| m.name == "<init>" && m.access & PUBLIC != 0)
                .map(|m| m.descriptor.as_str())
                .collect()
        } else {
            continue;
        };
        let fixed = inherited_notifications(&name, l);
        if descriptors.is_empty() && !fixed {
            continue;
        }
        let binary = l
            .classes
            .loaded(&name)
            .map(|id| l.classes.binary_name(id))
            .unwrap_or_else(|| name.replace('/', "."));
        c.extend([
            W::Call(word(&binary, l)),
            W::LocalGet(KEY),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
        ]);
        if fixed {
            c.extend([W::I32Const(1), W::LocalSet(IMMUTABLE)]);
        }
        for desc in &descriptors {
            let desc = l.classes.original_descriptor(desc).into_owned();
            let mut rest = desc
                .strip_prefix('(')
                .context("MBean constructor descriptor")?;
            c.extend([
                W::LocalGet(KEY),
                W::Call(word("Public constructor of the MBean", l)),
                W::RefNull(NULL_REF),
            ]);
            let mut count = 0;
            while !rest.starts_with(')') {
                let before = rest;
                read_value(&mut rest, &mut |_| Ok(0))?;
                let param = &before[..before.len() - rest.len()];
                let ty = if param.starts_with('[') {
                    param.replace('/', ".")
                } else {
                    descriptor_type_name(param)
                };
                count += 1;
                c.extend([
                    W::Call(word(&format!("p{count}"), l)),
                    W::Call(word("", l)),
                    W::RefNull(NULL_REF),
                    W::Call(word(&ty, l)),
                    W::StructNew(l.builtin_instance(builtin(ParameterInfo))),
                ]);
            }
            c.extend([
                W::ArrayNewFixed {
                    array_type_index: l.classes.load("[Ljavax/management/MBeanParameterInfo;")?,
                    array_size: count,
                },
                W::StructNew(l.builtin_instance(builtin(ConstructorInfo))),
            ]);
        }
        c.extend([
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: descriptors.len() as u32,
            },
            W::LocalSet(CONSTRUCTORS),
            W::Br(1),
            W::End,
        ]);
    }
    c.push(W::End);
    Ok(())
}

// NotificationBroadcasterSupport supplies fixed metadata unless an intervening
// class overrides getNotificationInfo. Walk the same concrete hierarchy used
// for constructor metadata, without linking any application methods.
fn inherited_notifications<R: Read + Seek>(name: &str, l: &mut Linker<R>) -> bool {
    let mut current = name.to_owned();
    let mut visited = BTreeSet::new();
    while visited.insert(current.clone()) {
        if current == builtin(NotificationSupport).name() {
            return true;
        }
        let Some(file) = l.classes.bean_file(&current) else {
            break;
        };
        if file.methods.iter().any(|m| {
            m.name == "getNotificationInfo"
                && m.descriptor.starts_with("()")
                && m.access & (PUBLIC | STATIC) == PUBLIC
        }) {
            return false;
        }
        let Some(parent) = file.super_class.as_ref() else {
            break;
        };
        current.clone_from(parent);
    }
    false
}

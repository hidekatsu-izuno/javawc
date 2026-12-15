//! Resolve enabled decorators without constructing a delegate or invoking a factory.
use super::*;
use crate::wasm::bytecode::{
    cdi::{self, Class as C},
    documents::{cast, field, nonnull, throw, virtual_call},
};
type Code = Vec<W<'static>>;
const E: BlockType = BlockType::Empty;
const NIL: W<'static> = W::RefNull(NULL_REF);
const SUPPLIED: u32 = 3;
const RESULTS: u32 = 4;
const COUNT: u32 = 5;
const CURRENT: u32 = 6;

fn emit_type<R: Read + Seek>(
    class: u32,
    ty: u32,
    arguments: Vec<Argument>,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    if arguments.is_empty() {
        c.push(W::Call(l.class_mirror(ty).1));
    } else {
        let signature = Type::Class {
            name: l.classes.name(ty).into(),
            arguments,
            owner: None,
        };
        points::emit_type(class, &signature, l, c)?;
    }
    Ok(())
}

fn descriptor<R: Read + Seek>(
    class: u32,
    layout: u32,
    array: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<u32> {
    let (site, annotations) = delegate(class, l)?;
    let global = l.global(Value::Ref(layout));
    let scope = l.classes.load(BeanScope::Dependent.name())?;
    let key = format!("javawc:decorator:{}", l.classes.name(class));
    let identifier = l.string_literal(&key.encode_utf16().collect::<Vec<_>>()).1;
    c.extend([
        W::GlobalGet(global),
        W::RefIsNull,
        W::If(E),
        NIL,
        W::I32Const(2),
        W::ArrayNewDefault(array),
        W::Call(l.class_mirror(class).1),
        W::Call(l.class_mirror(scope).1),
    ]);
    let (_, types) = qualifiers::predicate(class, None, None, array, c, l)?;
    c.extend([
        W::I32Const(l.points.register(class, None, vec![])),
        NIL,
        W::I32Const(types),
        W::I64Const(i64::MIN),
        W::I32Const(-1),
        W::Call(identifier),
    ]);
    emit_type(class, site.ty, site.arguments, l, c)?;
    qualifiers::point(&annotations, array, l, c)?;
    cdi::points::set(layout, l, c)?;

    let mut decorated = std::collections::BTreeSet::new();
    let mut owner = Some(class);
    while let Some(current) = owner {
        decorated.extend(l.classes.superinterfaces(current).iter().copied());
        owner = l.classes.parent(current);
    }
    decorated.remove(&l.classes.load_builtin(Builtin::Serializable));
    for &ty in &decorated {
        emit_type(class, ty, generics::arguments(class, &[], ty, l)?, l, c)?;
    }
    c.push(W::ArrayNewFixed {
        array_type_index: array,
        array_size: decorated.len() as u32,
    });
    cdi::points::set(layout, l, c)?;
    c.extend([W::StructNew(layout), W::GlobalSet(global), W::End]);
    Ok(global)
}

pub(in crate::wasm::bytecode) fn resolve<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    selection::discover(l)?;
    nonnull(1, l, c);
    nonnull(2, l, c);
    let set = Builtin::by_name("java/util/Set").unwrap();
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(set, "isEmpty", "()Z", l)?),
        W::If(E),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([W::End, W::LocalGet(2)]);
    c.extend([W::LocalGet(2), W::Call(l.validate_cdi_qualifiers())]);
    cdi::points::set(id, l, c)?;
    c.push(W::LocalSet(SUPPLIED));
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let layout = l.builtin_instance(Builtin::Cdi(C::DecoratorDescriptor));
    // Resolve the private implementation class from the manager itself.
    let matches = l
        .virtual_call(
            id,
            &MethodRef {
                class: Builtin::Cdi(C::CdiManager).name().into(),
                name: "matchesDelegate".into(),
                descriptor:
                    "(Ljava/util/Set;Ljava/util/Set;Ljava/lang/reflect/Type;Ljava/util/Set;)Z"
                        .into(),
            },
            false,
        )?
        .0;
    let mut descriptors = std::collections::BTreeMap::new();
    let mut units: Vec<_> = l.bean_discovery.xml_decorators.keys().copied().collect();
    units.sort_unstable();
    let mut plans = vec![];
    for unit in units.into_iter().map(Some).chain([None]) {
        let classes = enabled(unit, None, l)?;
        for &class in &classes {
            if let std::collections::btree_map::Entry::Vacant(entry) = descriptors.entry(class) {
                entry.insert(descriptor(class, layout, array, l, c)?);
            }
        }
        plans.push((unit, classes));
    }
    c.extend([
        W::I32Const(descriptors.len() as i32),
        W::ArrayNewDefault(array),
        W::LocalSet(RESULTS),
        W::Block(E),
    ]);
    for (unit, classes) in plans {
        if let Some(unit) = unit {
            field(id, 0, 0, c);
            c.extend([W::I32Const((unit + 1) as i32), W::I32Eq, W::If(E)]);
        }
        if classes.is_empty() {
            // Reject invalid qualifiers even if there are no enabled decorators.
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::LocalGet(SUPPLIED),
                W::Call(l.class_mirror(OBJECT).1),
                W::LocalGet(SUPPLIED),
                W::Call(matches),
                W::Drop,
            ]);
        }
        for class in classes {
            c.extend([
                W::GlobalGet(descriptors[&class]),
                W::LocalSet(CURRENT),
                W::LocalGet(0),
                W::LocalGet(1),
                W::LocalGet(SUPPLIED),
            ]);
            field(layout, 15, CURRENT, c);
            field(layout, 16, CURRENT, c);
            c.extend([
                W::Call(matches),
                W::If(E),
                W::LocalGet(RESULTS),
                cast(array),
                W::LocalGet(COUNT),
                W::LocalGet(CURRENT),
                W::ArraySet(array),
                W::LocalGet(COUNT),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(COUNT),
                W::End,
            ]);
        }
        if unit.is_some() {
            c.extend([W::Br(1), W::End]);
        }
    }
    c.push(W::End);
    cdi::points::list_prefix(id, array, RESULTS, COUNT, CURRENT, l, c)?;
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

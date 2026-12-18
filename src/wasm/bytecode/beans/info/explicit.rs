//! Explicit BeanInfo providers in application archives.
use super::*;
use crate::wasm::bytecode::exceptions;
const PROVIDER: Builtin = Builtin::Beans(BeanInfo);
const BEAN: Builtin = Builtin::Beans(BeanDescriptor);
pub(super) const FIELD: u32 = 4;
const BEAN_DESC: &str = "()Ljava/beans/BeanDescriptor;";
pub(super) const METHOD_DESCS: &str = "()[Ljava/beans/MethodDescriptor;";

pub(super) fn candidates<R: Read + Seek>(
    l: &mut Linker<R>,
) -> Result<std::collections::BTreeMap<String, u32>> {
    // A field owner named only in an annotation string has no classfile
    // reference. Keep its mirror reachable for reflective field lookup.
    let mut owners = std::collections::BTreeSet::new();
    let mut mutable_accessors = false;
    let mut children = l.classes.bean_subtypes(|file| {
        mutable_accessors = mutable_accessors || file.may_change_bean_accessors();
        if let Ok(members) = file.annotated_members("Ljava/beans/BeanProperty;") {
            for member in members {
                let Ok(annotations) =
                    file.runtime_member_annotations(&member.name, &member.descriptor, false)
                else {
                    continue;
                };
                for annotation in annotations {
                    use crate::java::classfile::AnnotationValue;
                    if annotation.descriptor != "Ljava/beans/BeanProperty;" {
                        continue;
                    }
                    let Some(AnnotationValue::Array(values)) =
                        annotation.elements.get("enumerationValues")
                    else {
                        continue;
                    };
                    for value in values {
                        let AnnotationValue::String(units) = value else {
                            continue;
                        };
                        let expression = String::from_utf16_lossy(units);
                        let Some((owner, _)) = expression.rsplit_once('.') else {
                            continue;
                        };
                        if owner.contains('.') {
                            owners.insert(owner.replace('.', "/"));
                        } else if !owner.is_empty() {
                            let end = file.name.rfind(['/', '$']).map_or(0, |i| i + 1);
                            owners.insert(format!("{}{owner}", &file.name[..end]));
                        }
                    }
                }
            }
        }
    });
    for owner in owners {
        if l.classes.bean_file(&owner).is_some()
            && let Ok(ty) = l.classes.load(&owner)
        {
            l.class_mirror(ty);
        }
    }
    let mut parents = vec![BeanInfo.name().to_owned(), SimpleBeanInfo.name().to_owned()];
    let mut candidates = std::collections::BTreeMap::new();
    while let Some(parent) = parents.pop() {
        for name in children.remove(&parent).unwrap_or_default() {
            let ty = l.classes.load(&name)?;
            if l.classes.access(ty) & (ABSTRACT | INTERFACE) == 0 {
                l.reflect_allocate(ty)?;
                candidates.insert(name.replace('/', "."), l.class_mirror(ty).1);
            }
            parents.push(name);
        }
    }
    if mutable_accessors || !candidates.is_empty() {
        l.use_custom_bean_accessors();
    }
    Ok(candidates)
}

// Reuse scratch locals after automatic discovery. RESULT and DESCRIPTOR
// remain available as fallbacks for null answers from SimpleBeanInfo.
pub(super) fn apply<R: Read + Seek>(
    class: u32,
    candidates: std::collections::BTreeMap<String, u32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<bool> {
    c.push(W::RefNull(NULL_REF));
    c.push(W::LocalSet(INFO));
    if candidates.is_empty() {
        return Ok(false);
    }
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let equals = virtual_call(Builtin::String, "equals", EQUALS, l)?;
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(FLAGS),
        W::I32Const(USE_ALL_BEANINFO),
        W::I32Ne,
        W::BrIf(0),
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::Class, "getName", GET_STRING, l)?),
        W::LocalTee(KEY),
        W::Call(word("BeanInfo", l)),
        W::Call(l.concatenate_strings(2)),
        W::LocalTee(NAME),
        W::LocalGet(NAME),
        W::I32Const(46),
        W::Call(virtual_call(Builtin::String, "lastIndexOf", "(I)I", l)?),
        W::I32Const(1),
        W::I32Add,
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(TYPE),
        W::Call(call(
            class,
            INTROSPECTOR,
            "getBeanInfoSearchPath",
            "()[Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(GROUPS),
        W::I32Const(-2),
        W::LocalSet(INDEX),
        W::Loop(BlockType::Empty),
        // Try the sibling FooBeanInfo, the bean itself, then search packages.
        W::LocalGet(INDEX),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(KEY),
        W::LocalSet(NAME),
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(GROUPS),
        cast(strings),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(2),
        W::LocalGet(GROUPS),
        cast(strings),
        W::LocalGet(INDEX),
        W::ArrayGet(strings),
        W::Call(word(".", l)),
        W::LocalGet(TYPE),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(NAME),
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for (name, mirror) in candidates {
        c.extend([
            W::LocalGet(NAME),
            W::Call(word(&name, l)),
            W::Call(equals),
            W::If(BlockType::Empty),
            W::Call(mirror),
            W::Br(1),
            W::End,
        ]);
    }
    c.extend([W::Br(1), W::End, W::LocalSet(SCRATCH)]);
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(SCRATCH),
        W::Call(virtual_call(Builtin::Class, "newInstance", GET_OBJECT, l)?),
        W::LocalSet(CANDIDATES),
        W::Br(2),
    ]);
    // Exit the try on success. Constructor exceptions skip this candidate.
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(SCRATCH),
        W::RefTestNonNull(HeapType::Concrete(
            l.classes.load_builtin(Builtin::Exception),
        )),
        W::BrIf(1),
        W::LocalGet(SCRATCH),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    c.extend([
        W::LocalGet(CANDIDATES),
        W::Call(virtual_call(PROVIDER, "getBeanDescriptor", BEAN_DESC, l)?),
        W::LocalSet(SCRATCH),
        W::LocalGet(INDEX),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(SCRATCH),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    // A package may serve several beans with the same simple name.
    validate_accessors(l, c)?;
    c.extend([
        W::Else,
        W::LocalGet(SCRATCH),
        W::Call(virtual_call(BEAN, "getBeanClass", GET_CLASS, l)?),
        W::LocalGet(0),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(2),
        W::End,
        W::End,
        W::LocalGet(CANDIDATES),
        W::LocalSet(INFO),
        W::LocalGet(SCRATCH),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(SCRATCH),
        W::LocalSet(DESCRIPTOR),
        W::End,
        W::LocalGet(INFO),
        W::Call(virtual_call(
            PROVIDER,
            "getPropertyDescriptors",
            DESCRIPTORS,
            l,
        )?),
        W::LocalTee(SCRATCH),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(SCRATCH),
        W::LocalTee(EXPLICIT_PROPERTIES),
        W::LocalSet(RESULT),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(true)
}

fn validate_accessors<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.push(W::Block(BlockType::Empty));
    for (getter, desc, owner, method) in [
        (
            "getPropertyDescriptors",
            DESCRIPTORS,
            PROPERTY,
            "getReadMethod",
        ),
        (
            "getMethodDescriptors",
            METHOD_DESCS,
            Builtin::Beans(MethodDescriptor),
            "getMethod",
        ),
    ] {
        let array = l.classes.load(&desc[2..])?;
        let accessor = "()Ljava/lang/reflect/Method;";
        c.extend([
            W::LocalGet(CANDIDATES),
            W::Call(virtual_call(PROVIDER, getter, desc, l)?),
            W::LocalTee(ENTRIES),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::LocalSet(POSITION),
            W::Loop(BlockType::Empty),
            W::LocalGet(POSITION),
            W::LocalGet(ENTRIES),
            cast(array),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(5),
            W::LocalGet(ENTRIES),
            cast(array),
            W::LocalGet(POSITION),
            W::ArrayGet(array),
            W::LocalTee(READER),
            W::Call(virtual_call(owner, method, accessor, l)?),
            W::LocalSet(METHOD),
            W::LocalGet(POSITION),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(POSITION),
        ]);
        if owner == PROPERTY {
            c.extend([
                W::LocalGet(METHOD),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(READER),
                W::Call(virtual_call(owner, "getWriteMethod", accessor, l)?),
                W::LocalSet(METHOD),
                W::End,
            ]);
        }
        c.extend([
            W::LocalGet(METHOD),
            W::RefIsNull,
            W::BrIf(0),
            W::LocalGet(METHOD),
            W::Call(virtual_call(
                Builtin::Method,
                "getDeclaringClass",
                GET_CLASS,
                l,
            )?),
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Class,
                "isAssignableFrom",
                ASSIGNABLE,
                l,
            )?),
            W::BrIf(2),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    c.extend([W::Br(3), W::End]);
    Ok(())
}

pub(super) fn delegate<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend(get(class, FIELD, 0));
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    c.extend(get(class, FIELD, 0));
    c.extend([
        W::Call(virtual_call(PROVIDER, name, descriptor, l)?),
        W::Return,
        W::End,
    ]);
    Ok(())
}

// Keep the ordinary reflection path when the parent chain has no explicit
// metadata. Otherwise stop local discovery at the parent and consume its
// resolved arrays. A changed stop slot records an inherited provider even
// when the intermediate class has no provider of its own.
pub(super) fn inherit<R: Read + Seek>(
    class: u32,
    generic: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    const IGNORE_ALL: i32 = 3;
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(FLAGS),
        W::I32Const(IGNORE_ALL),
        W::I32Eq,
        W::BrIf(0),
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::Class, "getSuperclass", GET_CLASS, l)?),
        W::LocalTee(CLASS_CURSOR),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(CLASS_CURSOR),
        W::LocalGet(STOP),
        W::RefEq,
        W::BrIf(0),
        W::LocalGet(CLASS_CURSOR),
        W::Call(l.class_mirror(OBJECT).1),
        W::RefEq,
        W::BrIf(0),
        W::LocalGet(CLASS_CURSOR),
        W::LocalGet(STOP),
        // IGNORE_IMMEDIATE_BEANINFO applies only to the current class.
        W::I32Const(USE_ALL_BEANINFO),
        W::Call(call(
            class,
            INTROSPECTOR,
            "getBeanInfo",
            DISCOVER_STOP_FLAGS,
            l,
        )?),
        W::LocalSet(SCRATCH),
    ]);
    c.extend(get(generic, FIELD, SCRATCH));
    c.push(W::RefIsNull);
    c.extend(get(generic, 2, SCRATCH));
    c.extend([
        W::LocalGet(STOP),
        W::RefEq,
        W::I32And,
        W::BrIf(0),
        W::LocalGet(SCRATCH),
        W::LocalSet(INHERITED),
        W::LocalGet(CLASS_CURSOR),
        W::LocalSet(STOP),
        W::End,
    ]);
    Ok(())
}

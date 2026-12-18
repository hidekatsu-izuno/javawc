//! Custom violation paths. Branches can share the original validation path.
//! Copy the parent before adding a key, index or container to its suffix.
use super::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Step {
    Property,
    Bean,
    Element,
    Iterable,
    Container,
    Index,
    Key,
    Parameter,
}

pub(super) fn interfaces() -> Vec<Builtin> {
    let mut result = Vec::new();
    for class in annotation::jakarta::Class::all() {
        if class
            .name()
            .starts_with("jakarta/validation/ConstraintValidatorContext$ConstraintViolationBuilder")
        {
            result.push(Builtin::Annotation(annotation::Class::Jakarta(class)));
        }
    }
    result
}

pub(super) fn check<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) {
    field(class, 2, 0, c);
    c.push(W::If(EMPTY));
    throw(Builtin::IllegalStateException, l, c);
    c.push(W::End);
}

fn set(class: u32, slot: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: slot,
    }
}

pub(super) fn emit<R: Read + Seek>(
    step: Step,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    use Step::*;
    check(class, l, c);
    let path = l.builtin_instance(B(BeanPath));
    let current = match step {
        Element => 4,
        Container => 3,
        Bean | Iterable => 1,
        _ => 2,
    };
    let parent = current + 1;
    field(class, 3, 0, c);
    c.push(W::LocalSet(current));
    if matches!(step, Parameter) {
        field(path, 7, current, c);
        c.extend([W::I32Const(6), W::I32Ne, W::If(EMPTY)]);
        throw(Builtin::IllegalStateException, l, c);
        c.push(W::End);
        field(path, 0, current, c);
        c.push(W::LocalSet(parent));
        field(path, 5, parent, c);
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(J(C::List), "get", "(I)Ljava/lang/Object;", l)?),
            W::LocalSet(current),
            W::LocalGet(0),
            cast(class),
            W::LocalGet(parent),
            W::LocalGet(current),
            W::LocalGet(current),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::LocalGet(1),
            W::I32Const(7),
            W::I32Add,
            W::I32Const(0),
            W::StructNew(path),
            set(class, 3),
            W::LocalGet(0),
        ]);
        return Ok(vec![PAYLOAD; 2]);
    }
    if matches!(step, Property | Bean | Element) {
        c.extend([W::LocalGet(0), cast(class)]);
        field(path, 7, current, c);
        c.extend([W::I32Const(2), W::I32Eq, W::If(BlockType::Result(PAYLOAD))]);
        field(path, 0, current, c);
        c.extend([W::Else, W::LocalGet(current), W::End]);
        if matches!(step, Bean) {
            c.extend([W::RefNull(NULL_REF), W::Call(concat::word("", l))]);
        } else {
            c.extend([W::LocalGet(1), W::LocalGet(1)]);
        }
        let tag = match step {
            Property => 0,
            Element => 1,
            _ => 2,
        };
        c.extend([
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::I32Const(tag),
            W::I32Const(0),
            W::StructNew(path),
            W::LocalTee(current),
            set(class, 3),
        ]);
        if !matches!(step, Element) {
            c.push(W::LocalGet(0));
            return Ok(vec![PAYLOAD; 2]);
        }
    }
    field(path, 0, current, c);
    c.push(W::LocalSet(parent));
    nonnull_with(parent, Builtin::IllegalStateException, l, c);
    c.extend([W::LocalGet(current), cast(path)]);
    for slot in 0..9 {
        match (slot, step) {
            (2, Iterable | Index | Key) => {
                let concat = virtual_call(
                    Builtin::String,
                    "concat",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    l,
                )?;
                field(path, 1, parent, c);
                c.extend([W::Call(concat::word("[", l)), W::Call(concat)]);
                if !matches!(step, Iterable) {
                    c.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Result(PAYLOAD)),
                        W::LocalGet(1),
                        W::Call(virtual_call(Builtin::Object, "toString", STRING, l)?),
                        W::Else,
                        W::Call(concat::word("", l)),
                        W::End,
                        W::Call(concat),
                    ]);
                }
                c.extend([W::Call(concat::word("]", l)), W::Call(concat)]);
            }
            (3, Index) | (4, Key) | (5, Container) => c.push(W::LocalGet(1)),
            (6, Container) | (5, Element) => c.push(W::LocalGet(2)),
            (6, Element) => c.push(W::LocalGet(3)),
            (8, Iterable | Index | Key) => c.push(W::I32Const(1)),
            _ => field(path, slot, parent, c),
        }
    }
    c.extend([W::StructNew(path), set(path, 0), W::LocalGet(0)]);
    Ok(vec![PAYLOAD; 2])
}

// Use the signatures of the public builder interfaces, including the
// different covariant return types at each step.
pub(super) fn step(name: &str, desc: &str) -> Option<Step> {
    let step = match name {
        "addNode" | "addPropertyNode" => Step::Property,
        "addBeanNode" => Step::Bean,
        "addContainerElementNode" => Step::Element,
        "inIterable" => Step::Iterable,
        "inContainer" => Step::Container,
        "atIndex" => Step::Index,
        "atKey" => Step::Key,
        "addParameterNode" => Step::Parameter,
        _ => return None,
    };
    interfaces()
        .into_iter()
        .any(|b| b.method(name, desc).is_some())
        .then_some(step)
}

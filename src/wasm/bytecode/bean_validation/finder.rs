//! ConstraintFinder stores the query separately from the immutable metadata.
//! A descriptor may occur at multiple declaration sites with different origins.
use super::*;

#[derive(Clone, Copy)]
pub enum Query {
    New,
    Scope,
    Groups,
    Kinds,
    Has,
    All,
}

pub(super) const BEAN_SITES: u32 = 4;
pub(super) const PROPERTY_SITES: u32 = 7;
pub(super) const ELEMENT_SITES: u32 = 8;
const KINDS: &str = "[Ljava/lang/annotation/ElementType;";
const GROUPS: &str = "[Ljava/lang/Class;";

pub(super) fn emit<R: Read + Seek>(
    query: Query,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match query {
        Query::New => {
            let slot = match l.classes.builtin(class) {
                Some(B(BeanInfoImpl)) => BEAN_SITES,
                Some(B(PropertyInfoImpl | ParameterInfoImpl | ReturnInfoImpl | CrossInfoImpl)) => {
                    PROPERTY_SITES
                }
                _ => ELEMENT_SITES,
            };
            field(class, slot, 0, c);
            c.extend([
                W::RefNull(NULL_REF),
                W::RefNull(NULL_REF),
                W::I32Const(0),
                W::StructNew(l.builtin_instance(B(FinderImpl))),
            ]);
        }
        Query::Scope => {
            let scope = Builtin::by_name("jakarta/validation/metadata/Scope").unwrap();
            let local = l.object_constant(scope, "LOCAL_ELEMENT");
            nonnull_with(1, Builtin::NullPointerException, l, c);
            c.extend([
                W::Call(l.initialize(local.owner)),
                W::LocalGet(1),
                W::GlobalGet(local.index),
                W::RefEq,
                W::If(EMPTY),
                W::LocalGet(0),
                cast(class),
                W::I32Const(1),
                W::StructSet {
                    struct_type_index: class,
                    field_index: 3,
                },
                W::End,
                W::LocalGet(0),
            ]);
        }
        Query::Groups | Query::Kinds => {
            let (slot, name) = if matches!(query, Query::Groups) {
                (2, GROUPS)
            } else {
                (1, KINDS)
            };
            let array = l.classes.load(name)?;
            nonnull_with(1, Builtin::NullPointerException, l, c);
            // Snapshot the caller's varargs before returning the mutable finder.
            c.extend([
                W::LocalGet(1),
                cast(array),
                W::ArrayLen,
                W::ArrayNewDefault(array),
                W::LocalTee(2),
                cast(array),
                W::I32Const(0),
                W::LocalGet(1),
                cast(array),
                W::I32Const(0),
                W::LocalGet(1),
                cast(array),
                W::ArrayLen,
                W::ArrayCopy {
                    array_type_index_dst: array,
                    array_type_index_src: array,
                },
                W::LocalGet(0),
                cast(class),
                W::LocalGet(2),
                W::StructSet {
                    struct_type_index: class,
                    field_index: slot,
                },
                W::LocalGet(0),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        Query::All | Query::Has => return search(class, matches!(query, Query::Has), l, c),
    }
    Ok(Vec::new())
}

const SITE: u32 = 1;
const FILTER: u32 = 2;
const INDEX: u32 = 3;
const REQUEST: u32 = 4;
const ITER: u32 = 5;
const RESULT: u32 = 6;

fn search<R: Read + Seek>(
    class: u32,
    has: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let site = l.builtin_instance(B(RuleSite));
    if !has {
        custom::metadata::collection(J(C::LinkedHashSet), RESULT, l, c)?;
    }
    field(class, 0, 0, c);
    c.extend([
        W::LocalSet(SITE),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(SITE),
        W::RefIsNull,
        W::BrIf(1),
        W::Block(EMPTY),
    ]);
    field(class, 3, 0, c);
    field(site, 3, SITE, c);
    c.extend([W::I32Eqz, W::I32And, W::BrIf(0)]);
    filter(class, site, false, l, c)?;
    filter(class, site, true, l, c)?;
    if has {
        c.extend([W::I32Const(1), W::Return]);
    } else {
        c.push(W::LocalGet(RESULT));
        field(site, 1, SITE, c);
        c.extend([
            W::Call(virtual_call(J(C::Set), "add", "(Ljava/lang/Object;)Z", l)?),
            W::Drop,
        ]);
    }
    c.push(W::End);
    field(site, 0, SITE, c);
    c.extend([W::LocalSet(SITE), W::Br(0), W::End, W::End]);
    if has {
        c.push(W::I32Const(0));
    } else {
        c.extend([
            W::LocalGet(RESULT),
            W::Call(static_call(
                class,
                J(C::Collections),
                "unmodifiableSet",
                "(Ljava/util/Set;)Ljava/util/Set;",
                l,
            )?),
        ]);
    }
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

// A match exits the filter block. Exhaustion skips this site.
fn filter<R: Read + Seek>(
    class: u32,
    site: u32,
    groups: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let array = l.classes.load(if groups { GROUPS } else { KINDS })?;
    c.push(W::Block(EMPTY));
    field(class, if groups { 2 } else { 1 }, 0, c);
    c.extend([W::LocalTee(FILTER), W::RefIsNull, W::BrIf(0)]);
    if groups {
        c.extend([
            W::LocalGet(FILTER),
            cast(array),
            W::ArrayLen,
            W::I32Eqz,
            W::BrIf(0),
        ]);
    }
    c.extend([
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Loop(EMPTY),
        W::LocalGet(INDEX),
        W::LocalGet(FILTER),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(2),
        W::LocalGet(FILTER),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(REQUEST),
    ]);
    if groups {
        let default = l.classes.load(index::DEFAULT_GROUP)?;
        field(site, 4, SITE, c);
        c.extend([
            W::LocalGet(REQUEST),
            W::Call(l.class_mirror(default).1),
            W::RefEq,
            W::I32And,
            W::BrIf(1),
        ]);
        field(site, 1, SITE, c);
        c.extend([
            W::Call(virtual_call(
                B(Descriptor),
                "getGroups",
                "()Ljava/util/Set;",
                l,
            )?),
            W::Call(virtual_call(
                J(C::Set),
                "iterator",
                "()Ljava/util/Iterator;",
                l,
            )?),
            W::LocalSet(ITER),
            W::Block(EMPTY),
            W::Loop(EMPTY),
            W::LocalGet(ITER),
            W::Call(virtual_call(J(C::Iterator), "hasNext", "()Z", l)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(ITER),
            W::Call(virtual_call(J(C::Iterator), "next", OBJECT, l)?),
            W::LocalGet(REQUEST),
            W::Call(virtual_call(
                Builtin::Class,
                "isAssignableFrom",
                "(Ljava/lang/Class;)Z",
                l,
            )?),
            W::BrIf(3),
            W::Br(0),
            W::End,
            W::End,
        ]);
    } else {
        field(site, 2, SITE, c);
        c.extend([W::LocalGet(REQUEST), W::RefEq, W::BrIf(1)]);
    }
    c.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

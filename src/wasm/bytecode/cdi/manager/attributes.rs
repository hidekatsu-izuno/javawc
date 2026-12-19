//! Derive attributes from the supplied annotation view without resolving or
//! instantiating a bean. Direct annotations precede stereotype definitions.
use super::*;
use crate::wasm::bytecode::{cdiliteral, concat, instant::static_call};
use spi::{Class as S, call};
use crate::wasm::bytecode::Code;
const PENDING: u32 = 2;
const QUALIFIERS: u32 = 3;
const STEREOTYPES: u32 = 4;
const SCOPE: u32 = 5;
const NAME: u32 = 6;
const ITEM: u32 = 7;
const KIND: u32 = 8;
const TYPED: u32 = 9;
const TYPES: u32 = 10;
const TMP: u32 = 11;
const DEFAULT_SCOPE: u32 = 12;
const INDEX: u32 = 13;
const DIRECT_SIZE: u32 = 14;
const ROLES: u32 = 15;
const ALT: u32 = 16;
const CUSTOM: u32 = 17;

pub(super) fn get(name: &str, id: u32, c: &mut Code) {
    field(
        id,
        match name {
            "getTypes" => 0,
            "getQualifiers" => 1,
            "getScope" => 2,
            "getName" => 3,
            "getStereotypes" => 4,
            "isAlternative" => 5,
            _ => unreachable!(),
        },
        0,
        c,
    )
}

pub(in crate::wasm::bytecode::cdi) fn allocate<R: Read + Seek>(
    id: u32,
    class: &str,
    local: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let layout = l.allocate(id, class)?;
    let ctor = crate::java::classfile::MethodRef {
        class: class.into(),
        name: "<init>".into(),
        descriptor: "()V".into(),
    };
    let init = l
        .construct(id, &ctor, layout, layout)?
        .ok_or_else(|| anyhow::anyhow!("missing {class} constructor"))?;
    c.extend([
        W::Call(l.initialize(layout)),
        l.new_object(layout),
        W::LocalTee(local),
        W::Call(init),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode::cdi) fn invoke<R: Read + Seek>(
    class: &str,
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(
        Builtin::by_name(class).unwrap(),
        name,
        desc,
        l,
    )?))
}

fn default_name<R: Read + Seek>(
    member: bool,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.push(W::LocalGet(1));
    if member {
        let method = l
            .classes
            .load("jakarta/enterprise/inject/spi/AnnotatedMethod")?;
        c.extend([
            call(S::AnnotatedMember, "getJavaMember", l)?,
            invoke(
                "java/lang/reflect/Member",
                "getName",
                "()Ljava/lang/String;",
                l,
            )?,
            W::LocalSet(NAME),
            W::LocalGet(1),
        ]);
        l.type_test(method, c);
        c.push(W::If(E));
        for prefix in ["get", "is"] {
            let n = prefix.len() as i32;
            c.extend([
                W::LocalGet(NAME),
                W::Call(concat::word(prefix, l)),
                invoke("java/lang/String", "startsWith", "(Ljava/lang/String;)Z", l)?,
                W::LocalGet(NAME),
                invoke("java/lang/String", "length", "()I", l)?,
                W::I32Const(n),
                W::I32GtS,
                W::I32And,
                W::If(E),
                W::LocalGet(NAME),
                W::I32Const(n),
                invoke("java/lang/String", "substring", "(I)Ljava/lang/String;", l)?,
                W::LocalSet(NAME),
                W::Else,
            ]);
        }
        // An ordinary method keeps its exact spelling.
        c.extend([W::Br(2), W::End, W::End, W::LocalGet(NAME)]);
    } else {
        c.extend([
            call(S::AnnotatedType, "getJavaClass", l)?,
            invoke(
                "java/lang/Class",
                "getSimpleName",
                "()Ljava/lang/String;",
                l,
            )?,
        ]);
    }
    c.extend([
        W::Call(static_call(
            id,
            Builtin::by_name("java/beans/Introspector").unwrap(),
            "decapitalize",
            "(Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(NAME),
    ]);
    if member {
        c.push(W::End);
    }
    Ok(())
}

fn definition_error<R: Read + Seek>(message: &'static str, l: &mut Linker<R>, c: &mut Code) {
    spi::error(Builtin::CdiSpi(S::DefinitionException), message, l, c);
}

fn role(name: &str, c: &mut Code) {
    c.extend([
        W::LocalGet(ROLES),
        W::I32Const(injection::kinds::mask(name).unwrap()),
        W::I32And,
        W::If(E),
    ]);
}

pub(super) fn create<R: Read + Seek>(
    member: bool,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    let mut mirror = |name| -> Result<u32> {
        let ty = l.classes.load(name)?;
        Ok(l.class_mirror(ty).1)
    };
    let dependent = mirror("jakarta/enterprise/context/Dependent")?;
    let named = mirror("jakarta/inject/Named")?;
    let any = mirror("jakarta/enterprise/inject/Any")?;
    let alternative = mirror("jakarta/enterprise/inject/Alternative")?;
    let typed = mirror("jakarta/enterprise/inject/Typed")?;
    let object = mirror("java/lang/Object")?;
    let list = Builtin::by_name("java/util/List").unwrap();
    let set = Builtin::by_name("java/util/Set").unwrap();
    let add = virtual_call(set, "add", "(Ljava/lang/Object;)Z", l)?;
    let append = virtual_call(list, "addAll", "(Ljava/util/Collection;)Z", l)?;
    let size = virtual_call(list, "size", "()I", l)?;
    let array = virtual_call(set, "toArray", "()[Ljava/lang/Object;", l)?;
    allocate(id, "java/util/ArrayList", PENDING, l, c)?;
    for local in [QUALIFIERS, STEREOTYPES, TYPES] {
        allocate(id, "java/util/HashSet", local, l, c)?;
    }
    c.extend([
        W::LocalGet(PENDING),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::CdiSpi(S::Annotated),
            "getAnnotations",
            "()Ljava/util/Set;",
            l,
        )?),
        W::Call(append),
        W::Drop,
        W::LocalGet(PENDING),
        W::Call(size),
        W::LocalSet(DIRECT_SIZE),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(INDEX),
        W::LocalGet(PENDING),
        W::Call(size),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(PENDING),
        W::LocalGet(INDEX),
        W::Call(virtual_call(list, "get", "(I)Ljava/lang/Object;", l)?),
        W::LocalTee(ITEM),
        invoke(
            "java/lang/annotation/Annotation",
            "annotationType",
            "()Ljava/lang/Class;",
            l,
        )?,
        W::LocalTee(KIND),
        W::Call(l.cdi_annotation_roles()),
        W::LocalSet(ROLES),
    ]);
    role("isStereotype", c);
    c.extend([
        W::LocalGet(STEREOTYPES),
        W::LocalGet(KIND),
        W::Call(add),
        W::If(E),
        W::LocalGet(PENDING),
        W::LocalGet(0),
        W::LocalGet(KIND),
        call(S::BeanManager, "getStereotypeDefinition", l)?,
        W::Call(append),
        W::Drop,
        W::End,
        W::End,
    ]);
    role("isScope", c);
    // Direct annotations are processed first. Only consult stereotype
    // defaults when there is no explicit scope on the annotated element.
    c.extend([
        W::LocalGet(INDEX),
        W::LocalGet(DIRECT_SIZE),
        W::I32LtU,
        W::If(E),
        W::LocalGet(SCOPE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
    ]);
    definition_error("Multiple scopes declared on the same element", l, c);
    c.extend([
        W::End,
        W::LocalGet(KIND),
        W::LocalSet(SCOPE),
        W::Else,
        W::LocalGet(SCOPE),
        W::RefIsNull,
        W::If(E),
        W::LocalGet(DEFAULT_SCOPE),
        W::RefIsNull,
        W::If(E),
        W::LocalGet(KIND),
        W::LocalSet(DEFAULT_SCOPE),
        W::Else,
        W::LocalGet(DEFAULT_SCOPE),
        W::LocalGet(KIND),
        W::RefEq,
        W::I32Eqz,
        W::If(E),
    ]);
    definition_error("Conflicting default scopes on stereotypes", l, c);
    c.extend([
        W::End,
        W::End,
        W::End,
        W::End,
        W::End,
        W::LocalGet(KIND),
        W::Call(alternative),
        W::RefEq,
        W::If(E),
        W::I32Const(1),
        W::LocalSet(ALT),
        W::End,
        W::LocalGet(KIND),
        W::Call(named),
        W::RefEq,
        W::LocalGet(NAME),
        W::RefIsNull,
        W::I32And,
        W::If(E),
        W::LocalGet(ITEM),
        invoke("jakarta/inject/Named", "value", "()Ljava/lang/String;", l)?,
        W::LocalTee(NAME),
        invoke("java/lang/String", "isEmpty", "()Z", l)?,
        W::If(E),
    ]);
    default_name(member, id, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(NAME),
        W::Call(static_call(
            id,
            Builtin::CdiLiteral(cdiliteral::Class::NamedLiteral),
            "of",
            "(Ljava/lang/String;)Ljakarta/enterprise/inject/literal/NamedLiteral;",
            l,
        )?),
        W::LocalSet(ITEM),
        W::End,
        W::LocalGet(INDEX),
        W::LocalGet(DIRECT_SIZE),
        W::I32LtU,
        W::If(E),
        W::LocalGet(KIND),
        W::Call(typed),
        W::RefEq,
        W::If(E),
    ]);
    // Keep unmatched restrictions in a set so repeated entries are harmless.
    allocate(id, "java/util/HashSet", TYPED, l, c)?;
    c.extend([
        W::LocalGet(TYPED),
        W::LocalGet(ITEM),
        invoke(
            "jakarta/enterprise/inject/Typed",
            "value",
            "()[Ljava/lang/Class;",
            l,
        )?,
        W::Call(static_call(
            id,
            Builtin::by_name("java/util/Arrays").unwrap(),
            "asList",
            "([Ljava/lang/Object;)Ljava/util/List;",
            l,
        )?),
        W::Call(virtual_call(set, "addAll", "(Ljava/util/Collection;)Z", l)?),
        W::Drop,
        W::End,
    ]);
    role("isQualifier", c);
    c.extend([
        W::LocalGet(QUALIFIERS),
        W::LocalGet(ITEM),
        W::Call(add),
        W::Drop,
        W::LocalGet(KIND),
        W::Call(named),
        W::RefEq,
        W::LocalGet(KIND),
        W::Call(any),
        W::RefEq,
        W::I32Or,
        W::I32Eqz,
        W::If(E),
        W::I32Const(1),
        W::LocalSet(CUSTOM),
        W::End,
        W::End,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(QUALIFIERS),
    ]);
    cdiliteral::emit_constant(cdiliteral::Class::AnyLiteral, "INSTANCE", l, c)?;
    c.extend([
        W::Call(add),
        W::Drop,
        W::LocalGet(CUSTOM),
        W::I32Eqz,
        W::If(E),
        W::LocalGet(QUALIFIERS),
    ]);
    cdiliteral::emit_constant(cdiliteral::Class::DefaultLiteral, "INSTANCE", l, c)?;
    c.extend([W::Call(add), W::Drop, W::End]);

    // @Typed selects by raw class but retains the corresponding generic type.
    let parameterized = l.classes.load("java/lang/reflect/ParameterizedType")?;
    c.extend([
        W::LocalGet(1),
        call(S::Annotated, "getTypeClosure", l)?,
        W::Call(virtual_call(set, "iterator", ITER, l)?),
        W::LocalSet(TMP),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(TMP),
        invoke("java/util/Iterator", "hasNext", "()Z", l)?,
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(TMP),
        invoke("java/util/Iterator", "next", GET, l)?,
        W::LocalSet(ITEM),
        W::LocalGet(TYPED),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        W::LocalGet(TYPED),
        W::LocalGet(ITEM),
    ]);
    l.type_test(parameterized, c);
    c.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(ITEM),
        invoke(
            "java/lang/reflect/ParameterizedType",
            "getRawType",
            "()Ljava/lang/reflect/Type;",
            l,
        )?,
        W::Else,
        W::LocalGet(ITEM),
        W::End,
        W::Call(virtual_call(set, "remove", "(Ljava/lang/Object;)Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::End,
        W::LocalGet(TYPES),
        W::LocalGet(ITEM),
        W::Call(add),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TYPED),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        W::LocalGet(TYPED),
        W::Call(virtual_call(set, "isEmpty", "()Z", l)?),
        W::I32Eqz,
        W::If(E),
    ]);
    definition_error("@Typed specifies a class outside the type closure", l, c);
    c.extend([
        W::End,
        W::End,
        W::LocalGet(DEFAULT_SCOPE),
        W::RefIsNull,
        W::If(E),
        W::Call(dependent),
        W::LocalSet(DEFAULT_SCOPE),
        W::End,
        W::LocalGet(TYPES),
        W::Call(object),
        W::Call(add),
        W::Drop,
    ]);
    for local in [TYPES, QUALIFIERS, STEREOTYPES] {
        if local == STEREOTYPES {
            c.extend([
                W::LocalGet(SCOPE),
                W::LocalGet(DEFAULT_SCOPE),
                W::LocalGet(SCOPE),
                W::RefIsNull,
                W::I32Eqz,
                W::TypedSelect(PAYLOAD),
                W::LocalGet(NAME),
            ]);
        }
        c.extend([W::LocalGet(local), W::Call(array)]);
        points::set(id, l, c)?;
    }
    c.extend([
        W::LocalGet(ALT),
        W::StructNew(l.builtin_instance(B(Attributes))),
    ]);
    let mut locals = vec![PAYLOAD; 11];
    locals.extend([I; 5]);
    Ok(locals)
}

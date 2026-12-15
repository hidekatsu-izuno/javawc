//! Accessors for a single @AroundInvoke chain. All stages see the same
//! parameter array and context map, even when an interceptor replaces the array.
use super::*;
use crate::wasm::bytecode::{
    documents::{cast, field, throw},
    instant::static_call,
    reflection::Type,
};

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    reference: &MethodRef,
    invocation: &Invocation,
    l: &mut Linker<R>,
) -> Result<Body> {
    let target = match &invocation.target {
        Endpoint::Executable(method, _) => Some(method),
        Endpoint::Lifecycle(_) => None,
    };
    let constructing = target.is_some_and(|r| r.name == CONSTRUCTOR);
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let mut code = Vec::new();
    let c = &mut code;
    match reference.name.as_str() {
        "getTarget" if constructing => constructed(class, 0, array, c),
        "getConstructor" if constructing => {
            let constructor = target.unwrap();
            let owner = l.classes.load(&constructor.class)?;
            l.injection_member(owner, constructor, c)?;
        }
        "getTarget" => field(class, 0, 0, c),
        "getTimer" | "getConstructor" => c.push(W::RefNull(NULL_REF)),
        "getMethod" if constructing || target.is_none() => c.push(W::RefNull(NULL_REF)),
        "getParameters" | "setParameters" if target.is_none() => {
            throw(Builtin::IllegalStateException, l, c)
        }
        "getMethod" => {
            let target = target.unwrap();
            let owner = l.classes.load(&target.class)?;
            let slot = l.find_method(owner, target, false)?;
            c.push(W::Call(l.proxy_method_object(
                class,
                slot.owner,
                &slot.method,
            )?));
        }
        "getParameters" | "getContextData" => {
            field(class, 1, 0, c);
            c.extend([
                cast(array),
                W::I32Const(i32::from(reference.name == "getContextData")),
                W::ArrayGet(array),
            ]);
        }
        "setParameters" => {
            validate(array, target.unwrap(), l, c)?;
            field(class, 1, 0, c);
            c.extend([
                cast(array),
                W::I32Const(0),
                W::LocalGet(1),
                W::ArraySet(array),
            ]);
        }
        "getInterceptorBindings" if reference.descriptor == "()Ljava/util/Set;" => {
            // All instances of this generated context describe the same method.
            // Construct its immutable binding set only when first requested.
            let cache = l.global(Value::Ref(OBJECT));
            c.extend([W::GlobalGet(cache), W::RefIsNull, W::If(BlockType::Empty)]);
            for binding in invocation.chain.bindings.iter() {
                let name = binding
                    .descriptor
                    .strip_prefix('L')
                    .and_then(|d| d.strip_suffix(';'))
                    .context("invalid interceptor binding descriptor")?;
                let ty = l.classes.load(name)?;
                let mut instances = std::mem::take(&mut l.annotation_instances);
                let emitted = instances.emit_instance(ty, binding, l, c);
                l.annotation_instances = instances;
                emitted?;
            }
            c.extend([
                W::ArrayNewFixed {
                    array_type_index: array,
                    array_size: invocation.chain.bindings.len() as u32,
                },
                W::Call(static_call(
                    class,
                    Builtin::by_name("java/util/Set").unwrap(),
                    "of",
                    "([Ljava/lang/Object;)Ljava/util/Set;",
                    l,
                )?),
                W::GlobalSet(cache),
                W::End,
                W::GlobalGet(cache),
            ]);
        }
        "getInterceptorBinding" | "getInterceptorBindings" => {
            return crate::wasm::bytecode::cdi::bindings::emit(
                class,
                &reference.name,
                &reference.descriptor,
                l,
                code,
            );
        }
        _ => bail!("unsupported invocation context method {}", reference.name),
    }
    c.push(W::End);
    Ok(Body::new([], code))
}

fn validate<R: Read + Seek>(
    array: u32,
    target: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (mut descriptor, _) = target
        .descriptor
        .strip_prefix('(')
        .and_then(|d| d.split_once(')'))
        .context("invalid intercepted method descriptor")?;
    let mut types = Vec::new();
    while !descriptor.is_empty() {
        types.push(Type::parse(&mut descriptor, l)?);
    }
    // Weld treats null as an array of length zero. Reject changes before
    // updating the shared state so callers may handle a failed replacement.
    c.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::End,
        W::I32Const(types.len() as i32),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(W::End);
    for (i, ty) in types.into_iter().enumerate() {
        let arg = [
            W::LocalGet(1),
            cast(array),
            W::I32Const(i as i32),
            W::ArrayGet(array),
        ];
        c.extend(arg.clone());
        match ty {
            Type::Primitive(primitive) => {
                let wrapper = l.classes.load_builtin(Builtin::Wrapper(primitive));
                l.type_test(wrapper, c);
            }
            Type::Reference(expected) => {
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(1),
                    W::Else,
                ]);
                c.extend(arg);
                l.type_test(expected, c);
                c.push(W::End);
            }
        }
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        throw(Builtin::IllegalArgumentException, l, c);
        c.push(W::End);
    }
    Ok(())
}

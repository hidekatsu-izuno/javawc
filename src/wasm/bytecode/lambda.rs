//! Ahead-of-time LambdaMetafactory linkage and WasmGC capture objects.

use std::io::{Read, Seek};

use anyhow::{Context, Result, bail, ensure};
use wasm_encoder::{BlockType, HeapType, Instruction as W};

use crate::java::classfile::{
    ClassFile, DynamicCall, Literal, MethodHandle, MethodRef, Number, PUBLIC,
};

use super::{
    Body, Signature, Value,
    boxing::Primitive,
    classes::OBJECT,
    exceptions::{self, Builtin, LinkageFailure, PAYLOAD, TAG},
    link::{CONSTRUCTOR, Linker, NULL_REF, narrow},
    reflection::Type,
};

const FACTORY: &str = "java/lang/invoke/LambdaMetafactory";
const METAFACTORY: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodType;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/CallSite;";
const ALT_METAFACTORY: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;[Ljava/lang/Object;)Ljava/lang/invoke/CallSite;";
const SERIALIZABLE: i32 = 1;
const MARKERS: i32 = 2;
const BRIDGES: i32 = 4;
const VOID: Type = Type::Primitive(Primitive::Void);

pub(super) fn is_bootstrap(site: &DynamicCall<'_>) -> bool {
    site.bootstrap.class == FACTORY
}

pub(super) fn check_bootstrap(site: &DynamicCall<'_>) -> Result<()> {
    ensure!(
        site.handle_kind == 6
            && !site.interface
            && is_bootstrap(site)
            && matches!(
                (
                    site.bootstrap.name.as_str(),
                    site.bootstrap.descriptor.as_str()
                ),
                ("metafactory", METAFACTORY) | ("altMetafactory", ALT_METAFACTORY)
            ),
        "unsupported LambdaMetafactory bootstrap {}{}",
        site.bootstrap.name,
        site.bootstrap.descriptor
    );
    Ok(())
}

#[derive(Clone)]
struct MethodType {
    params: Vec<Type>,
    result: Type,
}

impl MethodType {
    fn read<R: Read + Seek>(descriptor: &str, linker: &mut Linker<R>) -> Result<Self> {
        let (mut arguments, mut result) = descriptor
            .strip_prefix('(')
            .and_then(|descriptor| descriptor.split_once(')'))
            .context("invalid lambda method descriptor")?;
        let mut params = Vec::new();
        while !arguments.is_empty() {
            let param = Type::parse(&mut arguments, linker)?;
            ensure!(param != VOID, "void lambda parameter");
            params.push(param);
        }
        let result_type = Type::parse(&mut result, linker)?;
        ensure!(result.is_empty(), "trailing lambda method descriptor");
        ensure!(
            params
                .iter()
                .map(|ty| ty.value().unwrap().slots())
                .sum::<usize>()
                <= 255,
            "too many lambda parameter slots"
        );
        Ok(Self {
            params,
            result: result_type,
        })
    }

    fn signature(&self) -> Signature {
        Signature {
            params: self.params.iter().map(|ty| ty.value().unwrap()).collect(),
            result: self.result.value(),
        }
    }
}

#[derive(Clone)]
struct Target {
    method_type: MethodType,
    function: Option<u32>,
    receiver: bool,
    constructor: Option<(u32, u32)>,
}

impl Target {
    fn link<R: Read + Seek>(
        owner: u32,
        handle: MethodHandle,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let MethodHandle {
            kind,
            target,
            interface,
        } = handle;
        let mut method_type = MethodType::read(&target.descriptor, linker)?;
        let mut constructor = None;
        let function = match kind {
            6 => Some(linker.call(owner, &target, interface)?),
            5 | 9 => {
                ensure!(
                    interface == (kind == 9),
                    "lambda method handle has the wrong reference kind"
                );
                let (function, receiver) = linker.virtual_call(owner, &target, interface)?;
                let receiver = if interface {
                    linker.classes.load(&target.class)?
                } else {
                    receiver
                };
                method_type.params.insert(0, Type::Reference(receiver));
                Some(function)
            }
            7 => {
                let (function, receiver) = linker.special_call(owner, &target, interface)?;
                method_type.params.insert(0, Type::Reference(receiver));
                Some(function)
            }
            8 => {
                ensure!(
                    !interface && target.name == CONSTRUCTOR && method_type.result == VOID,
                    "lambda constructor handle requires an instance constructor"
                );
                let class = linker.allocate(owner, &target.class)?;
                constructor = Some((class, linker.initialize(class)));
                method_type.result = Type::Reference(class);
                linker.construct(owner, &target, class, class)?
            }
            _ => bail!("unsupported lambda implementation handle kind {kind}"),
        };
        Ok(Self {
            method_type,
            function,
            receiver: matches!(kind, 5 | 7 | 9),
            constructor,
        })
    }
}

#[derive(Clone)]
pub(super) struct Lambda {
    name: String,
    descriptors: Vec<String>,
    captures: Vec<Type>,
    instantiated: MethodType,
    target: Target,
    serialized: Option<Serialized>,
}

#[derive(Clone)]
struct Serialized {
    owner: u32,
    interface: u32,
    kind: u8,
    implementation: MethodRef,
    instantiated: String,
}

impl Lambda {
    pub fn replacement(&self) -> Option<usize> {
        self.serialized.as_ref().map(|_| self.descriptors.len())
    }

    pub fn method(&self, method: &MethodRef) -> Option<usize> {
        if method.name == "writeReplace"
            && method.descriptor == "()Ljava/lang/Object;"
            && self.serialized.is_some()
        {
            return self.replacement();
        }
        if method.name == self.name {
            return self
                .descriptors
                .iter()
                .position(|descriptor| *descriptor == method.descriptor);
        }
        None
    }

    pub fn declarations(&self, class: &str) -> Vec<(u16, MethodRef)> {
        self.descriptors
            .iter()
            .enumerate()
            .map(|(index, descriptor)| {
                (
                    PUBLIC | if index != 0 { 0x0040 } else { 0 },
                    MethodRef {
                        class: class.into(),
                        name: self.name.clone(),
                        descriptor: descriptor.clone(),
                    },
                )
            })
            .chain(self.serialized.as_ref().map(|_| {
                (
                    crate::java::classfile::PRIVATE,
                    MethodRef {
                        class: class.into(),
                        name: "writeReplace".into(),
                        descriptor: "()Ljava/lang/Object;".into(),
                    },
                )
            }))
            .collect()
    }

    pub fn emit<R: Read + Seek>(
        &self,
        class: u32,
        index: usize,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        if let Some(metadata) = &self.serialized
            && index == self.descriptors.len()
        {
            let proxy = linker.builtin_instance(Builtin::Serialization(
                super::resource::serialization::Class::Lambda,
            ));
            let array = linker.classes.load("[Ljava/lang/Object;")?;
            let mut code = vec![W::I32Const(metadata.kind.into())];
            for (index, capture) in self.captures.iter().enumerate() {
                super::documents::field(class, index as u32, 0, &mut code);
                if let Type::Primitive(primitive) = capture {
                    code.push(W::Call(linker.wrapper_factory(*primitive)));
                }
            }
            code.extend([
                W::ArrayNewFixed {
                    array_type_index: array,
                    array_size: self.captures.len() as u32,
                },
                W::Call(linker.class_mirror(metadata.owner).1),
            ]);
            let interface = linker.classes.name(metadata.interface).to_owned();
            let target = &metadata.implementation;
            for value in [
                &interface,
                &self.name,
                &self.descriptors[0],
                &target.class,
                &target.name,
                &target.descriptor,
                &metadata.instantiated,
            ] {
                code.push(W::Call(super::concat::word(value, linker)));
            }
            code.extend([W::StructNew(proxy), W::End]);
            return Ok((
                Signature {
                    params: vec![Value::Ref(class)],
                    result: Some(Value::Ref(OBJECT)),
                },
                Body::new([], code),
            ));
        }
        let method_type = MethodType::read(&self.descriptors[index], linker)?;
        let mut signature = method_type.signature();
        signature.params.insert(0, Value::Ref(class));
        let temporary = signature.params.len() as u32;
        let instance = temporary + 1;
        let heap = HeapType::Concrete(class);
        let mut code = Vec::new();

        if let Some((class, initialize)) = self.target.constructor {
            code.extend([
                W::Call(initialize),
                W::StructNewDefault(class),
                W::LocalTee(instance),
            ]);
            if self.target.function.is_none() {
                code.push(W::Drop);
            }
        }
        let mut target_arguments = self.target.method_type.params.iter().copied();
        for (field, &captured) in self.captures.iter().enumerate() {
            code.extend([
                W::LocalGet(0),
                W::RefCastNonNull(heap),
                W::StructGet {
                    struct_type_index: class,
                    field_index: field as u32,
                },
            ]);
            adapt(
                captured,
                target_arguments.next().unwrap(),
                temporary,
                linker,
                &mut code,
            )?;
        }
        for (index, ((&erased, &instantiated), target)) in method_type
            .params
            .iter()
            .zip(&self.instantiated.params)
            .zip(target_arguments)
            .enumerate()
        {
            code.push(W::LocalGet(index as u32 + 1));
            adapt(erased, instantiated, temporary, linker, &mut code)?;
            adapt(instantiated, target, temporary, linker, &mut code)?;
        }
        if let Some(target) = self.target.function {
            code.push(W::Call(target));
        }
        if self.target.constructor.is_some() {
            code.push(W::LocalGet(instance));
        }
        adapt(
            self.target.method_type.result,
            self.instantiated.result,
            temporary,
            linker,
            &mut code,
        )?;
        adapt(
            self.instantiated.result,
            method_type.result,
            temporary,
            linker,
            &mut code,
        )?;
        code.push(W::End);
        let locals = [PAYLOAD]
            .into_iter()
            .chain(self.target.constructor.map(|_| PAYLOAD));
        Ok((signature, Body::new(locals, code)))
    }
}

/// Capture the injection owner and its provider queue so later get() calls share its lifetime.
pub(super) fn bean_provider<R: Read + Seek>(
    interface: u32,
    bean: u32,
    function: u32,
    linker: &mut Linker<R>,
) -> u32 {
    let method_type = MethodType {
        params: vec![],
        result: Type::Reference(bean),
    };
    let class = linker
        .classes
        .define_lambda(bean, vec![interface], &[Value::Ref(OBJECT); 2]);
    linker.register_lambda(
        class,
        Lambda {
            serialized: None,
            name: "get".into(),
            descriptors: vec!["()Ljava/lang/Object;".into()],
            captures: vec![Type::Reference(OBJECT); 2],
            instantiated: method_type.clone(),
            target: Target {
                method_type: MethodType {
                    params: vec![Type::Reference(OBJECT); 2],
                    ..method_type
                },
                function: Some(function),
                receiver: false,
                constructor: None,
            },
        },
    );
    class
}

pub(super) fn identity<R: Read + Seek>(interface: u32, linker: &mut Linker<R>) -> Body {
    let sam = super::sam::FUNCTION;
    let object = Type::Reference(OBJECT);
    let method_type = MethodType {
        params: vec![object],
        result: object,
    };
    let class = linker
        .classes
        .define_lambda(interface, vec![interface], &[]);
    linker.register_lambda(
        class,
        Lambda {
            serialized: None,
            name: sam.method.into(),
            descriptors: vec![sam.descriptor.into()],
            captures: Vec::new(),
            instantiated: method_type.clone(),
            target: Target {
                method_type,
                function: None,
                receiver: false,
                constructor: None,
            },
        },
    );
    let singleton = linker.global(Value::Ref(class));
    super::resource::singleton(class, singleton, [])
}

pub(super) fn compile<R: Read + Seek>(
    owner: u32,
    class: &ClassFile,
    site: &DynamicCall<'_>,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    match compile_resolved(owner, class, site, linker) {
        Ok(compiled) => Ok(compiled),
        Err(error) => {
            let Some(missing) = error
                .downcast_ref::<LinkageFailure>()
                .filter(|failure| failure.class == Builtin::NoClassDefFoundError)
                .and_then(|failure| failure.message.as_deref())
            else {
                return Err(error);
            };
            // Lambda method types and implementation handles are resolved at
            // the invokedynamic site. Merely linking its caller cannot fail
            // when an optional dependency is absent.
            let signature = linker.signature(&site.descriptor)?;
            let body = missing_type(signature.params.len() as u32, missing, linker);
            Ok((signature, body))
        }
    }
}

fn missing_type<R: Read + Seek>(temporary: u32, missing: &str, linker: &mut Linker<R>) -> Body {
    let seen = linker.global(Value::Int);
    let name = super::concat::word(&missing.replace('/', "."), linker);
    let detail = super::concat::word(missing, linker);
    let mut code = vec![
        W::GlobalGet(seen),
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::I32Const(1),
        W::GlobalSet(seen),
    ];
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::ClassNotFoundException),
        W::RefNull(NULL_REF),
        W::Call(name),
        true,
    ));
    code.extend([W::End, W::LocalSet(temporary)]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::NoClassDefFoundError),
        W::LocalGet(temporary),
        W::Call(detail),
        true,
    ));
    if linker.classes.target_release() == 8 {
        code.push(W::LocalSet(temporary));
        let detail = super::concat::word(
            &format!("java.lang.NoClassDefFoundError: {missing}"),
            linker,
        );
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::BootstrapMethodError),
            W::LocalGet(temporary),
            W::Call(detail),
            true,
        ));
    }
    code.extend([W::Throw(TAG), W::End]);
    Body::new([PAYLOAD], code)
}

fn compile_resolved<R: Read + Seek>(
    owner: u32,
    class: &ClassFile,
    site: &DynamicCall<'_>,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    check_bootstrap(site)?;
    let factory = MethodType::read(&site.descriptor, linker)?;
    let Type::Reference(interface) = factory.result else {
        bail!("lambda factory must return an interface");
    };
    let [sam, target, instantiated, extra @ ..] = site.arguments else {
        bail!("missing LambdaMetafactory arguments");
    };
    let sam = class.method_type(*sam)?;
    linker.check_lambda_interface(owner, interface, Some((&site.name, &sam)))?;
    let mut descriptors = vec![sam];
    let mut interfaces = vec![interface];
    let serializable = if site.bootstrap.name == "altMetafactory" {
        alternate(
            owner,
            class,
            extra,
            &mut interfaces,
            &mut descriptors,
            linker,
        )?
    } else {
        ensure!(extra.is_empty(), "unexpected LambdaMetafactory arguments");
        false
    };
    let instantiated_descriptor = class.method_type(*instantiated)?;
    let instantiated = MethodType::read(&instantiated_descriptor, linker)?;
    let handle = class.method_handle(*target)?;
    let serialized = serializable.then(|| Serialized {
        owner,
        interface,
        kind: handle.kind,
        implementation: handle.target.clone(),
        instantiated: instantiated_descriptor,
    });
    let target = Target::link(owner, handle, linker)?;
    for descriptor in &descriptors {
        let shape = MethodType::read(descriptor, linker)?;
        ensure!(
            shape.params.len() == instantiated.params.len(),
            "lambda interface and instantiated arity differ"
        );
        for (&erased, &specialized) in shape.params.iter().zip(&instantiated.params) {
            ensure!(
                same_or_subtype(specialized, erased, linker),
                "invalid instantiated lambda parameter"
            );
        }
        ensure!(
            same_or_subtype(instantiated.result, shape.result, linker),
            "invalid instantiated lambda return type"
        );
    }
    ensure!(
        target.method_type.params.len() == factory.params.len() + instantiated.params.len(),
        "lambda captures and invocation parameters do not match the implementation method arity"
    );
    for (index, (&capture, &expected)) in factory
        .params
        .iter()
        .zip(&target.method_type.params)
        .enumerate()
    {
        ensure!(
            capture == expected
                || index == 0 && target.receiver && same_or_subtype(capture, expected, linker),
            "lambda capture does not match implementation parameter"
        );
    }
    let signature = factory.signature();
    let implementation = linker
        .classes
        .define_lambda(owner, interfaces, &signature.params);
    let mut code = Vec::new();
    let singleton = factory
        .params
        .is_empty()
        .then(|| linker.global(Value::Ref(implementation)));
    if let Some(singleton) = singleton {
        code.extend([
            W::GlobalGet(singleton),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
    }
    let initialize = linker.lambda_initializer(implementation);
    if let Some(initialize) = initialize {
        initialize_proxy(initialize, factory.params.len() as u32, linker, &mut code)?;
    }
    if target.receiver && !factory.params.is_empty() {
        code.push(W::LocalGet(0));
        exceptions::check_nonnull(
            &mut code,
            0,
            linker.exception(Builtin::NullPointerException),
        );
        code.push(W::Drop);
    }
    for (index, capture) in factory.params.iter().enumerate() {
        code.push(W::LocalGet(index as u32));
        if let Type::Primitive(primitive) = capture {
            code.extend(narrow(primitive.descriptor()));
        }
    }
    code.push(W::StructNew(implementation));
    if let Some(singleton) = singleton {
        code.extend([W::GlobalSet(singleton), W::End, W::GlobalGet(singleton)]);
    }
    code.push(W::End);
    linker.register_lambda(
        implementation,
        Lambda {
            serialized,
            name: site.name.clone(),
            descriptors,
            captures: factory.params,
            instantiated,
            target,
        },
    );
    Ok((
        signature,
        Body::new(initialize.into_iter().map(|_| PAYLOAD), code),
    ))
}

fn initialize_proxy<R: Read + Seek>(
    initialize: u32,
    cause: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let internal = linker.exception(Builtin::InternalError);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([W::Call(initialize), W::Br(2)]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(cause));
    exceptions::wrap_cause(internal, cause, linker, code)?;
    code.extend([W::Throw(TAG), W::End]);
    Ok(())
}

fn alternate<R: Read + Seek>(
    owner: u32,
    class: &ClassFile,
    arguments: &[u16],
    interfaces: &mut Vec<u32>,
    descriptors: &mut Vec<String>,
    linker: &mut Linker<R>,
) -> Result<bool> {
    let mut indices = arguments.iter().copied();
    let flags = integer(class, &mut indices)?;
    ensure!(
        flags & !(SERIALIZABLE | MARKERS | BRIDGES) == 0,
        "unknown altMetafactory flags"
    );
    if flags & MARKERS != 0 {
        let count = integer(class, &mut indices)?;
        ensure!(count >= 0, "negative altMetafactory interface count");
        for _ in 0..count {
            let name =
                class.class_ref(indices.next().context("missing altMetafactory interface")?)?;
            let marker = linker.classes.load(&name)?;
            linker.check_lambda_interface(owner, marker, None)?;
            if !interfaces.contains(&marker) {
                interfaces.push(marker);
            }
        }
    }
    if flags & BRIDGES != 0 {
        let count = integer(class, &mut indices)?;
        ensure!(count >= 0, "negative altMetafactory bridge count");
        for _ in 0..count {
            let descriptor =
                class.method_type(indices.next().context("missing altMetafactory bridge")?)?;
            if !descriptors.contains(&descriptor) {
                descriptors.push(descriptor);
            }
        }
    }
    if flags & SERIALIZABLE != 0 {
        let serializable = linker.classes.load_builtin(Builtin::Serializable);
        if !interfaces.contains(&serializable) {
            interfaces.push(serializable);
        }
    }
    ensure!(
        indices.next().is_none(),
        "unexpected altMetafactory arguments"
    );
    Ok(flags & SERIALIZABLE != 0)
}

fn integer(class: &ClassFile, indices: &mut impl Iterator<Item = u16>) -> Result<i32> {
    let index = indices.next().context("missing altMetafactory integer")?;
    let Literal::Number(Number::Int(value)) = class.literal(index)? else {
        bail!("altMetafactory expected a constant integer");
    };
    Ok(value)
}

fn same_or_subtype<R>(actual: Type, expected: Type, linker: &Linker<R>) -> bool {
    actual == expected
        || matches!(
            (actual, expected), (Type::Reference(actual), Type::Reference(expected))
            if linker.classes.is_assignable(actual, expected)
        )
}

fn adapt<R: Read + Seek>(
    from: Type,
    to: Type,
    temporary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if from == to {
        return Ok(());
    }
    if to == VOID {
        code.push(W::Drop);
        return Ok(());
    }
    ensure!(
        from != VOID,
        "a void lambda implementation cannot provide a value"
    );
    match (from, to) {
        (Type::Reference(from), Type::Reference(to)) => {
            if !linker.classes.is_assignable(from, to) {
                linker.checked_cast(to, temporary, code);
            }
        }
        (Type::Primitive(from), Type::Primitive(to)) => {
            ensure!(
                from.widens_to(to),
                "cannot widen lambda value from {} to {}",
                from.name(),
                to.name()
            );
            from.convert(to, code);
        }
        (Type::Primitive(from), Type::Reference(to)) => {
            let primitive = Primitive::by_wrapper(linker.classes.name(to)).unwrap_or(from);
            ensure!(
                from.widens_to(primitive),
                "invalid lambda boxing conversion"
            );
            from.convert(primitive, code);
            code.push(W::Call(linker.wrapper_factory(primitive)));
            let wrapper = linker.classes.load_builtin(Builtin::Wrapper(primitive));
            if !linker.classes.is_assignable(wrapper, to) {
                linker.checked_cast(to, temporary, code);
            }
        }
        (Type::Reference(from), Type::Primitive(to)) => unbox(from, to, temporary, linker, code)?,
    }
    Ok(())
}

fn unbox<R: Read + Seek>(
    from: u32,
    to: Primitive,
    temporary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let wrapper = Primitive::by_wrapper(linker.classes.name(from));
    let (owner, result) = if let Some(primitive) = wrapper {
        ensure!(
            primitive.widens_to(to),
            "invalid lambda unboxing conversion"
        );
        (Builtin::Wrapper(primitive), primitive)
    } else if to.number() {
        (Builtin::Number, to)
    } else {
        (Builtin::Wrapper(to), to)
    };
    let class = linker.classes.load_builtin(owner);
    if from != class {
        linker.checked_cast(class, temporary, code);
    }
    let name = match result {
        Primitive::Char => "charValue".into(),
        _ => format!("{}Value", result.name()),
    };
    let target = MethodRef {
        class: owner.name().into(),
        name,
        descriptor: format!("(){}", result.descriptor()),
    };
    code.push(W::Call(linker.virtual_call(OBJECT, &target, false)?.0));
    result.convert(to, code);
    Ok(())
}

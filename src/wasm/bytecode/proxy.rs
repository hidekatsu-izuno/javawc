//! Linked Java dynamic proxies and InvocationHandler calls.

mod type_resolution;

use std::{
    collections::{BTreeMap, HashSet},
    io::{Read, Seek},
};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, MethodRef, PRIVATE, PROTECTED, PUBLIC, STATIC, VARARGS};

use self::type_resolution::MissingType;

use super::{
    Body, Signature, Value,
    boxing::Primitive,
    classes::OBJECT,
    concat,
    documents::{cast, field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD, TAG},
    link::{Linker, NULL_REF},
    reflection::{CLASS_ID, Kind, Type},
};

pub(super) const FIELDS: &[ValType] = &[PAYLOAD];
pub(super) const HANDLER: Builtin = Builtin::Sam(super::sam::INVOCATION_HANDLER);
const INVOKE: &str =
    "(Ljava/lang/Object;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;";
const OBJECT_METHODS: &[(&str, &str)] = &[
    ("equals", "(Ljava/lang/Object;)Z"),
    ("hashCode", "()I"),
    ("toString", "()Ljava/lang/String;"),
];

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Method {
    Constructor,
    New,
    Class,
    IsClass,
    GetHandler,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        (
            "<init>",
            "(Ljava/lang/reflect/InvocationHandler;)V",
            Self::Constructor,
        ),
        (
            "newProxyInstance",
            "(Ljava/lang/ClassLoader;[Ljava/lang/Class;Ljava/lang/reflect/InvocationHandler;)Ljava/lang/Object;",
            Self::New,
        ),
        (
            "getProxyClass",
            "(Ljava/lang/ClassLoader;[Ljava/lang/Class;)Ljava/lang/Class;",
            Self::Class,
        ),
        ("isProxyClass", "(Ljava/lang/Class;)Z", Self::IsClass),
        (
            "getInvocationHandler",
            "(Ljava/lang/Object;)Ljava/lang/reflect/InvocationHandler;",
            Self::GetHandler,
        ),
    ];

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(n, d, method)| ((name, descriptor) == (n, d)).then_some(method))
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Constructor => PROTECTED,
            Self::Class => PUBLIC | STATIC | VARARGS,
            _ => PUBLIC | STATIC,
        }
    }
}

#[derive(Default)]
pub(super) struct Plan {
    pub needed: bool,
    shapes: BTreeMap<(Option<u32>, u8), Shape>,
    classes: BTreeMap<u32, Option<u32>>,
    interface_failures: BTreeMap<u32, Option<MissingType>>,
}

struct Shape {
    loader: Option<u32>,
    definition: Result<ProxyClass, MissingType>,
}

struct ProxyClass {
    class: u32,
    mirror: u32,
}

impl Plan {
    pub fn expand<R: Read + Seek>(
        &mut self,
        interfaces: &[u32],
        linker: &mut Linker<R>,
    ) -> Result<()> {
        if !self.needed {
            return Ok(());
        }
        let base = linker.classes.load_builtin(Builtin::Proxy);
        for interface in std::iter::once(None).chain(interfaces.iter().copied().map(Some)) {
            let failure = match interface {
                Some(interface) => self.interface_failure(interface, linker)?,
                None => None,
            };
            for (scope, owner) in linker.proxy_loaders(interface, base) {
                if self.shapes.contains_key(&(interface, scope)) {
                    continue;
                }
                let loader = (scope != 0).then(|| linker.loader(scope));
                let definition = if let Some(failure) = failure {
                    Err(failure)
                } else {
                    let class =
                        linker
                            .classes
                            .define_proxy(owner, base, interface, self.classes.len());
                    linker.reflect_allocate(class)?;
                    self.classes.insert(class, interface);
                    Ok(ProxyClass {
                        class,
                        mirror: linker.class_mirror(class).1,
                    })
                };
                self.shapes
                    .insert((interface, scope), Shape { loader, definition });
            }
        }
        Ok(())
    }

    fn interface_failure<R: Read + Seek>(
        &mut self,
        interface: u32,
        linker: &mut Linker<R>,
    ) -> Result<Option<MissingType>> {
        if let Some(&failure) = self.interface_failures.get(&interface) {
            return Ok(failure);
        }
        let mut failure = type_resolution::public_methods(interface, linker)?;
        if failure.is_none() {
            for parent in linker.classes.interfaces(interface).to_vec() {
                failure = self.interface_failure(parent, linker)?;
                if failure.is_some() {
                    break;
                }
            }
        }
        self.interface_failures.insert(interface, failure);
        Ok(failure)
    }

    pub fn contains(&self, class: u32) -> bool {
        self.classes.contains_key(&class)
    }

    pub fn method<R: Read + Seek>(
        &self,
        class: u32,
        name: &str,
        descriptor: &str,
        linker: &Linker<R>,
    ) -> Option<(u32, MethodRef)> {
        let interface = *self.classes.get(&class)?;
        if OBJECT_METHODS.contains(&(name, descriptor)) {
            return Some((
                OBJECT,
                MethodRef {
                    class: Builtin::Object.name().into(),
                    name: name.into(),
                    descriptor: descriptor.into(),
                },
            ));
        }
        let interface = interface?;
        std::iter::once(interface)
            .chain(linker.classes.superinterfaces(interface).iter().copied())
            .find_map(|owner| {
                linker
                    .reflected_declarations(owner, Kind::Method)
                    .into_iter()
                    .find(|(flags, method)| {
                        flags & (PUBLIC | STATIC | PRIVATE) == PUBLIC
                            && method.name == name
                            && method.descriptor == descriptor
                    })
                    .map(|(_, method)| (owner, method))
            })
    }

    pub fn declarations<R: Read + Seek>(
        &self,
        class: u32,
        linker: &Linker<R>,
    ) -> Vec<(u16, MethodRef)> {
        let Some(&interface) = self.classes.get(&class) else {
            return Vec::new();
        };
        let mut signatures: Vec<_> = OBJECT_METHODS
            .iter()
            .map(|&(name, descriptor)| (name.to_owned(), descriptor.to_owned()))
            .collect();
        if let Some(interface) = interface {
            for owner in std::iter::once(interface)
                .chain(linker.classes.superinterfaces(interface).iter().copied())
            {
                signatures.extend(
                    linker
                        .reflected_declarations(owner, Kind::Method)
                        .into_iter()
                        .filter(|(flags, _)| flags & (PUBLIC | STATIC | PRIVATE) == PUBLIC)
                        .map(|(_, method)| (method.name, method.descriptor)),
                );
            }
        }
        let mut unique = HashSet::new();
        signatures
            .into_iter()
            .filter(|signature| unique.insert(signature.clone()))
            .map(|(name, descriptor)| {
                (
                    PUBLIC | FINAL,
                    MethodRef {
                        class: linker.classes.name(class).into(),
                        name,
                        descriptor,
                    },
                )
            })
            .collect()
    }
}

#[derive(Clone, Copy)]
pub(super) struct Layout {
    class: u32,
    proxy: u32,
    array: u32,
    null: u32,
    invalid: u32,
    unknown: u32,
    not_proxy: u32,
}

impl Layout {
    pub fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        linker.classes.load("[Ljava/lang/Class;")?;
        Ok(Self {
            class: linker.classes.load_builtin(Builtin::Class),
            proxy: linker.classes.load_builtin(Builtin::Proxy),
            array: linker
                .classes
                .reference_array()
                .context("proxy interface array storage")?,
            null: linker.exception(Builtin::NullPointerException),
            invalid: linker.exception(Builtin::IllegalArgumentException),
            unknown: concat::word("interface list has no linked proxy class", linker),
            not_proxy: concat::word("not a proxy instance", linker),
        })
    }

    pub fn emit(self, method: Method, plan: &Plan, mut code: Vec<W<'static>>) -> Body {
        const CLASS: u32 = 1;
        let locals = match method {
            Method::Constructor => unreachable!("Proxy constructor is emitted directly"),
            Method::IsClass => {
                require(0, self.null, &mut code);
                field(self.class, CLASS_ID, 0, &mut code);
                code.push(W::LocalSet(CLASS));
                for &class in plan.classes.keys() {
                    code.extend([
                        W::LocalGet(CLASS),
                        W::I32Const(class as i32),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::I32Const(1),
                        W::Return,
                        W::End,
                    ]);
                }
                code.push(W::I32Const(0));
                vec![ValType::I32]
            }
            Method::GetHandler => {
                require(0, self.null, &mut code);
                for &class in plan.classes.keys() {
                    code.extend([
                        W::LocalGet(0),
                        W::RefTestNonNull(HeapType::Concrete(class)),
                        W::If(BlockType::Empty),
                    ]);
                    field(self.proxy, 0, 0, &mut code);
                    code.extend([W::Return, W::End]);
                }
                exceptions::throw_new_with_message(
                    self.invalid,
                    W::Call(self.not_proxy),
                    &mut code,
                );
                Vec::new()
            }
            Method::New | Method::Class => {
                let create = method == Method::New;
                if create {
                    require(2, self.null, &mut code);
                }
                require(1, self.null, &mut code);
                let key = if create { 3 } else { 2 };
                let mirror = key + 1;
                code.extend([
                    W::LocalGet(1),
                    cast(self.array),
                    W::ArrayLen,
                    W::LocalTee(key),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                for ((interface, _), shape) in &plan.shapes {
                    if interface.is_none() {
                        emit_shape(shape, create, mirror, &mut code);
                    }
                }
                code.extend([
                    W::End,
                    W::LocalGet(key),
                    W::I32Const(1),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                code.extend([
                    W::LocalGet(1),
                    cast(self.array),
                    W::I32Const(0),
                    W::ArrayGet(self.array),
                    W::LocalSet(mirror),
                ]);
                require(mirror, self.null, &mut code);
                field(self.class, CLASS_ID, mirror, &mut code);
                code.push(W::LocalSet(key));
                for ((interface, _), shape) in &plan.shapes {
                    let Some(interface) = interface else {
                        continue;
                    };
                    code.extend([
                        W::LocalGet(key),
                        W::I32Const(*interface as i32),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                    ]);
                    emit_shape(shape, create, mirror, &mut code);
                    code.push(W::End);
                }
                code.push(W::End);
                exceptions::throw_new_with_message(self.invalid, W::Call(self.unknown), &mut code);
                vec![ValType::I32, PAYLOAD]
            }
        };
        code.push(W::End);
        Body::new(locals, code)
    }
}

fn emit_shape(shape: &Shape, create: bool, temporary: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        shape.loader.map_or(W::RefNull(NULL_REF), W::Call),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    match &shape.definition {
        Ok(class) => {
            if create {
                code.extend([W::LocalGet(2), W::StructNew(class.class)]);
            } else {
                code.push(W::Call(class.mirror));
            }
            code.push(W::Return);
        }
        Err(failure) => failure.emit(temporary, code),
    }
    code.push(W::End);
}

fn require(local: u32, null: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(null));
    code.push(W::End);
}

pub(super) fn constructor<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Body {
    nonnull(1, linker, &mut code);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::StructSet {
            struct_type_index: class,
            field_index: 0,
        },
        W::End,
    ]);
    Body::new([], code)
}

pub(super) fn forward<R: Read + Seek>(
    class: u32,
    owner: u32,
    method: MethodRef,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let (get_method, cache_slot, member) = linker.proxy_method_object(class, owner, &method)?;
    let (mut params, mut output) = method
        .descriptor
        .strip_prefix('(')
        .and_then(|descriptor| descriptor.split_once(')'))
        .context("proxy method descriptor")?;
    let mut types = Vec::new();
    while !params.is_empty() {
        types.push(Type::parse(&mut params, linker)?);
    }
    let output = Type::parse(&mut output, linker)?;
    let signature = Signature {
        params: std::iter::once(Value::Ref(class))
            .chain(
                types
                    .iter()
                    .map(|parameter| parameter.value().expect("proxy parameter type")),
            )
            .collect(),
        result: output.value(),
    };
    let temporary = signature.params.len() as u32;
    let proxy = linker.classes.load_builtin(Builtin::Proxy);
    let invoke = virtual_call(HANDLER, "invoke", INVOKE, linker)?;
    let mut code = Vec::new();
    exceptions::open_catch(&mut code);
    field(proxy, 0, 0, &mut code);
    code.extend([
        W::LocalGet(0),
        W::I32Const(cache_slot as i32),
        W::I32Const(member as i32),
        W::Call(get_method),
    ]);
    if types.is_empty() {
        code.push(W::RefNull(NULL_REF));
    } else {
        let args = linker.classes.load("[Ljava/lang/Object;")?;
        for (index, ty) in types.iter().enumerate() {
            code.push(W::LocalGet(index as u32 + 1));
            if let Type::Primitive(primitive) = ty {
                code.push(W::Call(linker.wrapper_factory(*primitive)));
            }
        }
        code.push(W::ArrayNewFixed {
            array_type_index: args,
            array_size: types.len() as u32,
        });
    }
    code.push(W::Call(invoke));
    match output {
        Type::Reference(target) => linker.checked_cast(target, temporary, &mut code),
        Type::Primitive(Primitive::Void) => code.push(W::Drop),
        Type::Primitive(primitive) => {
            let wrapper = linker.classes.load_builtin(Builtin::Wrapper(primitive));
            code.push(W::LocalSet(temporary));
            nonnull(temporary, linker, &mut code);
            code.push(W::LocalGet(temporary));
            linker.checked_cast(wrapper, temporary, &mut code);
            code.extend([
                W::RefCastNonNull(HeapType::Concrete(wrapper)),
                W::StructGet {
                    struct_type_index: wrapper,
                    field_index: 0,
                },
            ]);
        }
    }
    code.push(W::Return);
    exceptions::close_catch(&mut code);
    rethrow(owner, &method, temporary, linker, &mut code)?;
    code.push(W::End);
    Ok((signature, Body::new([PAYLOAD], code)))
}

fn rethrow<R: Read + Seek>(
    owner: u32,
    method: &MethodRef,
    temporary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::LocalSet(temporary));
    let mut allowed = vec![
        linker.classes.load_builtin(Builtin::RuntimeException),
        linker.classes.load_builtin(Builtin::Error),
    ];
    let names = if let Some(class) = linker.classes.file(owner) {
        class
            .methods
            .iter()
            .find(|candidate| {
                candidate.name == method.name && candidate.descriptor == method.descriptor
            })
            .map(|method| method.exceptions.clone())
            .unwrap_or_default()
    } else {
        super::declarations::platform_method_exceptions(
            &method.class,
            &method.name,
            &method.descriptor,
            linker.classes.target_release(),
        )
        .iter()
        .map(|name| (*name).to_owned())
        .collect()
    };
    for name in names {
        if let Ok(class) = linker.classes.load(&name) {
            allowed.push(class);
        }
    }
    for class in allowed {
        code.push(W::LocalGet(temporary));
        linker.type_test(class, code);
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(temporary),
            W::Throw(TAG),
            W::End,
        ]);
    }
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::UndeclaredThrowableException),
        W::LocalGet(temporary),
        W::RefNull(NULL_REF),
        true,
    ));
    code.push(W::Throw(TAG));
    Ok(())
}

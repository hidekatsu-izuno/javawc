//! Linked Java dynamic proxies and InvocationHandler calls.

mod metadata;
mod type_resolution;

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    io::{Read, Seek},
};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{FINAL, MethodRef, PRIVATE, PROTECTED, PUBLIC, STATIC, VARARGS},
    wasm::dynamic_class::{PROXY_CLASS_KIND, PROXY_ORIGIN},
};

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
    resource::class_type::CLASS_KIND,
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

pub(super) fn is_object_method(method: &MethodRef) -> bool {
    OBJECT_METHODS.contains(&(method.name.as_str(), method.descriptor.as_str()))
}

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
    lists: BTreeSet<Vec<u32>>,
    read_metadata: bool,
    shapes: BTreeMap<(Vec<u32>, u8), Shape>,
    classes: BTreeMap<u32, Definition>,
    interface_failures: BTreeMap<u32, Option<MissingType>>,
}

struct Shape {
    loader: Option<u32>,
    interface_mirrors: Vec<u32>,
    definition: Result<ProxyClass, MissingType>,
}

struct ProxyClass {
    class: u32,
    mirror: u32,
    origin: Option<u32>,
}

struct Definition {
    interfaces: Vec<u32>,
    scope: u8,
}

impl Plan {
    pub fn register(&mut self, interfaces: Vec<u32>) {
        if interfaces.len() <= u16::MAX as usize {
            self.lists.insert(interfaces);
        }
    }

    pub fn expand<R: Read + Seek>(
        &mut self,
        interfaces: &[u32],
        linker: &mut Linker<R>,
    ) -> Result<()> {
        if !self.needed {
            return Ok(());
        }
        if !self.read_metadata {
            for interfaces in metadata::interfaces(linker)? {
                self.register(interfaces);
            }
            self.read_metadata = true;
        }
        let base = linker.classes.load_builtin(Builtin::Proxy);
        self.lists.insert(Vec::new());
        self.lists
            .extend(interfaces.iter().map(|&interface| vec![interface]));
        for interfaces in self.lists.clone() {
            let mut distinct = HashSet::new();
            if interfaces.iter().any(|&interface| {
                !distinct.insert(interface)
                    || !linker.classes.is_interface(interface)
                    || linker
                        .classes
                        .file(interface)
                        .is_some_and(|file| file.permitted_subclasses.is_some())
            }) {
                continue;
            }
            let loaders: Vec<_> = linker
                .proxy_loaders(&interfaces, base)
                .into_iter()
                .filter(|(scope, _)| !self.shapes.contains_key(&(interfaces.clone(), *scope)))
                .collect();
            if loaders.is_empty() {
                continue;
            }
            let mut failure = None;
            for &interface in &interfaces {
                failure = self.interface_failure(interface, linker)?;
                if failure.is_some() {
                    break;
                }
            }
            if failure.is_none() && interfaces.len() > 1 && !compatible_returns(&interfaces, linker)
            {
                continue;
            }
            let interface_mirrors = if linker.classes.shared_builtin_state() {
                interfaces
                    .iter()
                    .map(|&interface| linker.class_mirror(interface).1)
                    .collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            for (scope, owner) in loaders {
                let key = (interfaces.clone(), scope);
                let loader = (scope != 0).then(|| linker.loader(scope));
                let definition = if let Some(failure) = failure {
                    Err(failure)
                } else {
                    let class =
                        linker
                            .classes
                            .define_proxy(owner, base, &interfaces, self.classes.len());
                    linker.reflect_allocate(class)?;
                    self.classes.insert(
                        class,
                        Definition {
                            interfaces: interfaces.clone(),
                            scope,
                        },
                    );
                    Ok(ProxyClass {
                        class,
                        mirror: linker.class_mirror(class).1,
                        origin: linker.proxy_origin_mirror(class),
                    })
                };
                self.shapes.insert(
                    key,
                    Shape {
                        loader,
                        interface_mirrors: interface_mirrors.clone(),
                        definition,
                    },
                );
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

    pub fn interfaces(&self, class: u32) -> &[u32] {
        self.classes
            .get(&class)
            .map_or(&[], |definition| &definition.interfaces)
    }

    pub fn loader_scope(&self, class: u32) -> Option<u8> {
        self.classes.get(&class).map(|definition| definition.scope)
    }

    pub fn method<R: Read + Seek>(
        &self,
        class: u32,
        name: &str,
        descriptor: &str,
        linker: &Linker<R>,
    ) -> Option<(u32, MethodRef)> {
        let interfaces = &self.classes.get(&class)?.interfaces;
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
        interfaces.iter().find_map(|&interface| {
            let mut selected = None;
            for (owner, method) in interface_methods(interface, linker) {
                if method.name == name
                    && method.descriptor == descriptor
                    && selected
                        .as_ref()
                        .is_none_or(|(previous, _)| linker.classes.is_assignable(owner, *previous))
                {
                    selected = Some((owner, method));
                }
            }
            selected
        })
    }

    pub fn declarations<R: Read + Seek>(
        &self,
        class: u32,
        linker: &Linker<R>,
    ) -> Vec<(u16, MethodRef)> {
        let Some(definition) = self.classes.get(&class) else {
            return Vec::new();
        };
        let mut signatures: Vec<_> = OBJECT_METHODS
            .iter()
            .map(|&(name, descriptor)| (name.to_owned(), descriptor.to_owned()))
            .collect();
        for &interface in &definition.interfaces {
            signatures.extend(
                interface_methods(interface, linker)
                    .map(|(_, method)| (method.name, method.descriptor)),
            );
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

fn interface_methods<'a, R: Read + Seek>(
    interface: u32,
    linker: &'a Linker<R>,
) -> impl Iterator<Item = (u32, MethodRef)> + 'a {
    std::iter::once(interface)
        .chain(linker.classes.superinterfaces(interface).iter().copied())
        .flat_map(|owner| {
            linker
                .reflected_declarations(owner, Kind::Method)
                .into_iter()
                .filter(|(flags, _)| flags & (PUBLIC | STATIC | PRIVATE) == PUBLIC)
                .map(move |(_, method)| (owner, method))
        })
}

fn compatible_returns<R: Read + Seek>(interfaces: &[u32], linker: &mut Linker<R>) -> bool {
    let mut results = BTreeMap::<_, BTreeSet<_>>::new();
    for (_, method) in interfaces
        .iter()
        .flat_map(|&interface| interface_methods(interface, linker))
    {
        let (parameters, result) = method
            .descriptor
            .split_once(')')
            .expect("method descriptor");
        results
            .entry((method.name, parameters.to_owned()))
            .or_default()
            .insert(result.to_owned());
    }
    results
        .into_values()
        .filter(|results| results.len() > 1)
        .all(|results| {
            let classes: Option<Vec<_>> = results
                .iter()
                .map(|name| {
                    let class = if name.starts_with('[') {
                        name
                    } else {
                        name.strip_prefix('L')?.strip_suffix(';')?
                    };
                    linker.classes.load(class).ok()
                })
                .collect();
            classes.is_some_and(|classes| {
                classes.iter().any(|&result| {
                    classes
                        .iter()
                        .all(|&other| linker.classes.is_assignable(result, other))
                })
            })
        })
}

#[derive(Clone, Copy)]
pub(super) struct Layout {
    class: u32,
    proxy: u32,
    array: u32,
    object_class: Option<u32>,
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
            object_class: linker
                .classes
                .shared_builtin_state()
                .then(|| linker.object_class_function()),
            null: linker.exception(Builtin::NullPointerException),
            invalid: linker.exception(Builtin::IllegalArgumentException),
            unknown: concat::word("interface list has no linked proxy class", linker),
            not_proxy: concat::word("not a proxy instance", linker),
        })
    }

    pub fn emit(self, method: Method, plan: &Plan, mut code: Vec<W<'static>>) -> Body {
        let locals = match method {
            Method::Constructor => unreachable!("Proxy constructor is emitted directly"),
            Method::IsClass => {
                require(0, self.null, &mut code);
                field(self.class, CLASS_KIND, 0, &mut code);
                proxy_kind(&mut code);
                Vec::new()
            }
            Method::GetHandler => {
                require(0, self.null, &mut code);
                if let Some(classify) = self.object_class {
                    code.extend([
                        W::LocalGet(0),
                        W::Call(classify),
                        cast(self.class),
                        W::StructGet {
                            struct_type_index: self.class,
                            field_index: CLASS_KIND,
                        },
                    ]);
                    proxy_kind(&mut code);
                    code.push(W::If(BlockType::Empty));
                    field(self.proxy, 0, 0, &mut code);
                    code.extend([W::Return, W::End]);
                } else {
                    for &class in plan.classes.keys() {
                        code.extend([
                            W::LocalGet(0),
                            W::RefTestNonNull(HeapType::Concrete(class)),
                            W::If(BlockType::Empty),
                        ]);
                        field(self.proxy, 0, 0, &mut code);
                        code.extend([W::Return, W::End]);
                    }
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
                let length = if create { 3 } else { 2 };
                let index = length + 1;
                let temporary = index + 1;
                code.extend([
                    W::LocalGet(1),
                    cast(self.array),
                    W::ArrayLen,
                    W::LocalSet(length),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(index),
                    W::LocalGet(length),
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(1),
                    cast(self.array),
                    W::LocalGet(index),
                    W::ArrayGet(self.array),
                    W::LocalSet(temporary),
                ]);
                require(temporary, self.null, &mut code);
                code.extend([
                    W::LocalGet(index),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(index),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                let mut arities = BTreeMap::<_, Vec<_>>::new();
                for ((interfaces, _), shape) in &plan.shapes {
                    arities
                        .entry(interfaces.len())
                        .or_default()
                        .push((interfaces, shape));
                }
                for (arity, shapes) in arities {
                    code.extend([
                        W::LocalGet(length),
                        W::I32Const(arity as i32),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                    ]);
                    for (interfaces, shape) in shapes {
                        if arity == 0 {
                            emit_shape(shape, create, temporary, &mut code);
                            continue;
                        }
                        code.push(W::Block(BlockType::Empty));
                        for (index, &interface) in interfaces.iter().enumerate() {
                            code.extend([
                                W::LocalGet(1),
                                cast(self.array),
                                W::I32Const(index as i32),
                                W::ArrayGet(self.array),
                            ]);
                            if let Some(&expected) = shape.interface_mirrors.get(index) {
                                code.extend([W::Call(expected), W::RefEq]);
                            } else {
                                code.extend([
                                    cast(self.class),
                                    W::StructGet {
                                        struct_type_index: self.class,
                                        field_index: CLASS_ID,
                                    },
                                    W::I32Const(interface as i32),
                                    W::I32Eq,
                                ]);
                            }
                            code.extend([W::I32Eqz, W::BrIf(0)]);
                        }
                        emit_shape(shape, create, temporary, &mut code);
                        code.push(W::End);
                    }
                    code.push(W::End);
                }
                exceptions::throw_new_with_message(self.invalid, W::Call(self.unknown), &mut code);
                vec![ValType::I32, ValType::I32, PAYLOAD]
            }
        };
        code.push(W::End);
        Body::new(locals, code)
    }
}

fn proxy_kind(code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(PROXY_CLASS_KIND),
        W::I32And,
        W::I32Eqz,
        W::I32Eqz,
    ]);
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
                code.push(W::LocalGet(2));
                code.extend(class.origin.map(W::Call));
                code.push(W::StructNew(class.class));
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
    ]);
    if let Some(origin) = linker.proxy_origin_mirror(class) {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::Call(origin),
            W::StructSet {
                struct_type_index: class,
                field_index: PROXY_ORIGIN,
            },
        ]);
    }
    code.push(W::End);
    Body::new([], code)
}

pub(super) fn forward<R: Read + Seek>(
    class: u32,
    owner: u32,
    method: MethodRef,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let get_method = linker.proxy_method_object(class, owner, &method)?;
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
    code.extend([W::LocalGet(0), W::Call(get_method)]);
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
    rethrow(class, owner, &method, temporary, linker, &mut code);
    code.push(W::End);
    Ok((signature, Body::new([PAYLOAD], code)))
}

fn rethrow<R: Read + Seek>(
    proxy: u32,
    owner: u32,
    method: &MethodRef,
    temporary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalSet(temporary));
    let mut allowed = vec![
        linker.classes.load_builtin(Builtin::RuntimeException),
        linker.classes.load_builtin(Builtin::Error),
    ];
    allowed.extend(checked_exceptions(proxy, owner, method, linker));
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
}

fn checked_exceptions<R: Read + Seek>(
    proxy: u32,
    owner: u32,
    method: &MethodRef,
    linker: &mut Linker<R>,
) -> BTreeSet<u32> {
    if owner == OBJECT {
        return BTreeSet::new();
    }
    let mut owners = BTreeSet::from([owner]);
    for &interface in linker.proxy_interfaces(proxy) {
        owners.extend(
            interface_methods(interface, linker).filter_map(|(owner, declaration)| {
                (declaration.name == method.name && declaration.descriptor == method.descriptor)
                    .then_some(owner)
            }),
        );
    }
    let groups: Vec<Vec<_>> = owners
        .into_iter()
        .map(|owner| {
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
                    linker.classes.name(owner),
                    &method.name,
                    &method.descriptor,
                    linker.classes.target_release(),
                )
                .iter()
                .map(|name| (*name).to_owned())
                .collect()
            };
            names
                .iter()
                .filter_map(|name| linker.classes.load(name).ok())
                .collect()
        })
        .collect();
    groups
        .iter()
        .flatten()
        .copied()
        .filter(|&candidate| {
            groups.iter().all(|group| {
                group
                    .iter()
                    .any(|&allowed| linker.classes.is_assignable(candidate, allowed))
            })
        })
        .collect()
}

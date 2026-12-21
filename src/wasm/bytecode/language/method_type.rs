//! Interned method types from constant pools and runtime class mirrors.

mod descriptor;
pub(in crate::wasm::bytecode) mod factory;
pub(in crate::wasm::bytecode) mod render;
mod rewrite;

use std::io::{Read, Seek};

use anyhow::{Context, Result, ensure};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;

use super::{Builtin, Class, Linker, PAYLOAD, Primitive, exceptions};
use crate::wasm::bytecode::{
    Body, Signature, Value, arrays::Helper as ArrayHelper, concat, reflection::Type,
};

pub(in crate::wasm::bytecode) const BUILTIN: Builtin = Builtin::Language(Class::MethodType);
pub(in crate::wasm::bytecode) const FIELDS: [ValType; 11] = [
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
];
const RETURN: u32 = 0;
const PARAMETERS: u32 = 1;
const DESCRIPTOR: u32 = 2;
const DISPLAY: u32 = 3;
const PRIMITIVES: u32 = 4;
const WRAPPERS: u32 = 5;
pub(super) const PARAMETER_SLOTS: u32 = 6;
pub(super) const EXACT_INVOKER: u32 = 7;
pub(super) const INVOKER: u32 = 8;
// Array getters, setters, length, identity (T)T and zero ()T have disjoint
// signatures. Non-empty argument lists for empty() must never use this slot.
pub(super) const BASIC_HANDLE: u32 = 9;
pub(super) const VAR_INVOKERS: u32 = 10;
const VOID: Type = Type::Primitive(Primitive::Void);

#[derive(Clone, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) struct Constant {
    parameters: Vec<Type>,
    result: Type,
}

impl Constant {
    pub(in crate::wasm::bytecode) fn for_handle<R: Read + Seek>(
        caller: u32,
        parameters: &[Type],
        result: Type,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        for &ty in parameters.iter().chain([&result]) {
            if let Type::Reference(class) = ty {
                linker.check_class_access(caller, class)?;
            }
        }
        Ok(Self {
            parameters: parameters.to_vec(),
            result,
        })
    }

    pub(in crate::wasm::bytecode) fn resolve<R: Read + Seek>(
        caller: u32,
        descriptor: &str,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let (mut remaining, mut result) = descriptor
            .strip_prefix('(')
            .and_then(|value| value.split_once(')'))
            .context("invalid method type descriptor")?;
        let mut parameters = Vec::new();
        let mut slots = 0;
        while !remaining.is_empty() {
            let kind = resolve_type(caller, &mut remaining, linker)?;
            let value = kind.value().context("void method type parameter")?;
            slots += value.slots();
            ensure!(slots <= 255, "too many method type parameter slots");
            parameters.push(kind);
        }
        let return_type = resolve_type(caller, &mut result, linker)?;
        ensure!(result.is_empty(), "invalid method type return descriptor");
        Ok(Self {
            parameters,
            result: return_type,
        })
    }

    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        &self,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        let class = linker.builtin_instance(BUILTIN);
        let global = linker.global(Value::Ref(class));
        let mut code = vec![W::GlobalGet(global), W::RefIsNull, W::If(BlockType::Empty)];
        code.extend(self.fields(linker)?);
        code.extend([
            W::StructNew(class),
            W::Call(linker.intern_method_type()),
            W::GlobalSet(global),
            W::End,
            W::GlobalGet(global),
            W::End,
        ]);
        let signature = Signature {
            params: Vec::new(),
            result: Some(Value::Ref(class)),
        };
        Ok((signature, Body::new([], code)))
    }

    fn fields<R: Read + Seek>(&self, linker: &mut Linker<R>) -> Result<Vec<W<'static>>> {
        let class_array = linker.classes.load("[Ljava/lang/Class;")?;
        let mut code = vec![W::Call(self.result.mirror(linker))];
        let mut descriptor = String::from("(");
        let mut display = String::from("(");
        for (index, &parameter) in self.parameters.iter().enumerate() {
            code.push(W::Call(parameter.mirror(linker)));
            if index != 0 {
                display.push(',');
            }
            append(parameter, linker, &mut descriptor, &mut display);
        }
        descriptor.push(')');
        display.push(')');
        append(self.result, linker, &mut descriptor, &mut display);
        let primitives = self
            .parameters
            .iter()
            .copied()
            .chain([self.result])
            .any(|kind| matches!(kind, Type::Primitive(_)));
        let wrappers = wrapper(self.result, linker).is_some()
            || self
                .parameters
                .iter()
                .any(|&kind| wrapper(kind, linker).is_some_and(|kind| kind != Primitive::Void));
        code.extend([
            W::ArrayNewFixed {
                array_type_index: class_array,
                array_size: self.parameters.len() as u32,
            },
            W::Call(concat::word(&descriptor, linker)),
            W::Call(concat::word(&display, linker)),
            W::I32Const(i32::from(primitives)),
            W::I32Const(i32::from(wrappers)),
            W::I32Const(
                self.parameters
                    .iter()
                    .map(|p| p.value().unwrap().slots() as i32)
                    .sum(),
            ),
            W::RefNull(super::super::link::NULL_REF),
            W::RefNull(super::super::link::NULL_REF),
            W::RefNull(super::super::link::NULL_REF),
            W::RefNull(super::super::link::NULL_REF),
        ]);
        Ok(code)
    }
}

fn wrapper<R: Read + Seek>(kind: Type, linker: &Linker<R>) -> Option<Primitive> {
    match kind {
        Type::Reference(class) => Primitive::by_wrapper(linker.classes.name(class)),
        Type::Primitive(_) => None,
    }
}

fn resolve_type<R: Read + Seek>(
    caller: u32,
    descriptor: &mut &str,
    linker: &mut Linker<R>,
) -> Result<Type> {
    let kind = Type::parse(descriptor, linker)?;
    if let Type::Reference(class) = kind {
        linker.check_class_access(caller, class)?;
    }
    Ok(kind)
}

fn append<R: Read + Seek>(
    kind: Type,
    linker: &Linker<R>,
    descriptor: &mut String,
    display: &mut String,
) {
    match kind {
        Type::Primitive(primitive) => {
            descriptor.push_str(primitive.descriptor());
            display.push_str(primitive.name());
        }
        Type::Reference(class) => {
            let name = linker.classes.name(class);
            if name.starts_with('[') {
                descriptor.push_str(name);
            } else {
                descriptor.push('L');
                descriptor.push_str(name);
                descriptor.push(';');
            }
            display.push_str(&linker.classes.simple_name(class));
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    ReturnType,
    ParameterCount,
    ParameterType,
    LastParameterType,
    ParameterArray,
    ParameterList,
    Descriptor,
    TypeDescriptor,
    DescribeConstable,
    Display,
    HasPrimitives,
    HasWrappers,
    Equals,
    HashCode,
    Factory(factory::Factory),
    Edit(factory::Edit),
    Rewrite(rewrite::Rewrite),
    FromDescriptor,
}

impl Method {
    pub(super) const METHODS: [(&'static str, &'static str, Self); 34] = [
        ("returnType", "()Ljava/lang/Class;", Self::ReturnType),
        ("parameterCount", "()I", Self::ParameterCount),
        ("parameterType", "(I)Ljava/lang/Class;", Self::ParameterType),
        (
            "lastParameterType",
            "()Ljava/lang/Class;",
            Self::LastParameterType,
        ),
        (
            "parameterArray",
            "()[Ljava/lang/Class;",
            Self::ParameterArray,
        ),
        ("parameterList", "()Ljava/util/List;", Self::ParameterList),
        (
            "toMethodDescriptorString",
            "()Ljava/lang/String;",
            Self::Descriptor,
        ),
        (
            "describeConstable",
            "()Ljava/util/Optional;",
            Self::DescribeConstable,
        ),
        (
            "descriptorString",
            "()Ljava/lang/String;",
            Self::TypeDescriptor,
        ),
        ("toString", "()Ljava/lang/String;", Self::Display),
        ("hasPrimitives", "()Z", Self::HasPrimitives),
        ("hasWrappers", "()Z", Self::HasWrappers),
        ("equals", "(Ljava/lang/Object;)Z", Self::Equals),
        ("hashCode", "()I", Self::HashCode),
        (
            "methodType",
            "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            Self::Factory(factory::Factory::Empty),
        ),
        (
            "methodType",
            "(Ljava/lang/Class;Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            Self::Factory(factory::Factory::Single),
        ),
        (
            "methodType",
            "(Ljava/lang/Class;[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            Self::Factory(factory::Factory::Array),
        ),
        (
            "methodType",
            "(Ljava/lang/Class;Ljava/lang/Class;[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            Self::Factory(factory::Factory::Leading),
        ),
        (
            "methodType",
            "(Ljava/lang/Class;Ljava/util/List;)Ljava/lang/invoke/MethodType;",
            Self::Factory(factory::Factory::List),
        ),
        (
            "methodType",
            "(Ljava/lang/Class;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodType;",
            Self::Factory(factory::Factory::FromType),
        ),
        (
            "genericMethodType",
            "(I)Ljava/lang/invoke/MethodType;",
            Self::Factory(factory::Factory::Generic),
        ),
        (
            "genericMethodType",
            "(IZ)Ljava/lang/invoke/MethodType;",
            Self::Factory(factory::Factory::GenericArray),
        ),
        (
            "changeReturnType",
            "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            Self::Edit(factory::Edit::Return),
        ),
        (
            "changeParameterType",
            "(ILjava/lang/Class;)Ljava/lang/invoke/MethodType;",
            Self::Edit(factory::Edit::Parameter),
        ),
        (
            "insertParameterTypes",
            "(I[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            Self::Edit(factory::Edit::Insert {
                list: false,
                append: false,
            }),
        ),
        (
            "insertParameterTypes",
            "(ILjava/util/List;)Ljava/lang/invoke/MethodType;",
            Self::Edit(factory::Edit::Insert {
                list: true,
                append: false,
            }),
        ),
        (
            "appendParameterTypes",
            "([Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            Self::Edit(factory::Edit::Insert {
                list: false,
                append: true,
            }),
        ),
        (
            "appendParameterTypes",
            "(Ljava/util/List;)Ljava/lang/invoke/MethodType;",
            Self::Edit(factory::Edit::Insert {
                list: true,
                append: true,
            }),
        ),
        (
            "dropParameterTypes",
            "(II)Ljava/lang/invoke/MethodType;",
            Self::Edit(factory::Edit::Drop),
        ),
        (
            "erase",
            "()Ljava/lang/invoke/MethodType;",
            Self::Rewrite(rewrite::Rewrite::Erase),
        ),
        (
            "generic",
            "()Ljava/lang/invoke/MethodType;",
            Self::Rewrite(rewrite::Rewrite::Generic),
        ),
        (
            "wrap",
            "()Ljava/lang/invoke/MethodType;",
            Self::Rewrite(rewrite::Rewrite::Wrap),
        ),
        (
            "unwrap",
            "()Ljava/lang/invoke/MethodType;",
            Self::Rewrite(rewrite::Rewrite::Unwrap),
        ),
        (
            "fromMethodDescriptorString",
            "(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljava/lang/invoke/MethodType;",
            Self::FromDescriptor,
        ),
    ];

    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::Factory(_) | Self::FromDescriptor) {
            crate::java::classfile::STATIC
        } else {
            0
        }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::LastParameterType => 10,
            Self::TypeDescriptor | Self::DescribeConstable => 12,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::DescribeConstable => {
                code.extend([W::LocalGet(0), W::Call(linker.render_method_type(true))]);
                super::super::class_file::symbols::describe(class, true, 1, linker, code)?;
                return Ok(vec![PAYLOAD]);
            }
            Self::ReturnType => load(class, RETURN, code),
            Self::Descriptor | Self::TypeDescriptor | Self::Display => {
                let render = linker.render_method_type(!matches!(self, Self::Display));
                code.extend([W::LocalGet(0), W::Call(render)]);
            }
            Self::HasPrimitives => load(class, PRIMITIVES, code),
            Self::HasWrappers => load(class, WRAPPERS, code),
            Self::Equals => factory::equality(class, linker, code)?,
            Self::ParameterCount => {
                load_parameters(class, linker, code)?;
                code.push(W::ArrayLen);
            }
            Self::ParameterType => {
                let array = load_parameters(class, linker, code)?;
                code.extend([W::LocalGet(1), W::LocalGet(0)]);
                parameters_from_receiver(class, array, code);
                code.extend([W::ArrayLen, W::I32GeU, W::If(BlockType::Empty)]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::ArrayIndexOutOfBoundsException),
                ));
                code.extend([W::End, W::LocalGet(1), W::ArrayGet(array)]);
            }
            Self::LastParameterType => {
                let array = load_parameters(class, linker, code)?;
                code.extend([W::ArrayLen, W::I32Eqz, W::If(BlockType::Result(PAYLOAD))]);
                code.extend([W::Call(VOID.mirror(linker)), W::Else]);
                load_parameters(class, linker, code)?;
                load_parameters(class, linker, code)?;
                code.extend([
                    W::ArrayLen,
                    W::I32Const(1),
                    W::I32Sub,
                    W::ArrayGet(array),
                    W::End,
                ]);
            }
            Self::ParameterArray => {
                load(class, PARAMETERS, code);
                code.push(W::Call(linker.array_helper(ArrayHelper::Clone)));
            }
            Self::ParameterList => {
                let arrays = MethodRef {
                    class: "java/util/Arrays".into(),
                    name: "asList".into(),
                    descriptor: "([Ljava/lang/Object;)Ljava/util/List;".into(),
                };
                let collections = MethodRef {
                    class: "java/util/Collections".into(),
                    name: "unmodifiableList".into(),
                    descriptor: "(Ljava/util/List;)Ljava/util/List;".into(),
                };
                load(class, PARAMETERS, code);
                code.extend([
                    W::Call(linker.call(class, &arrays, false)?),
                    W::Call(linker.call(class, &collections, false)?),
                ]);
            }
            Self::HashCode => return hash_code(class, linker, code),
            Self::Factory(factory) => return factory.emit(class, linker, code),
            Self::Edit(edit) => return edit.emit(class, linker, code),
            Self::Rewrite(rewrite) => return rewrite.emit(class, linker, code),
            Self::FromDescriptor => return descriptor::emit(class, linker, code),
        }
        Ok(Vec::new())
    }
}

fn load(class: u32, field: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index: field,
        },
    ]);
}

fn parameters_from_receiver(class: u32, array: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index: PARAMETERS,
        },
        W::RefCastNonNull(HeapType::Concrete(array)),
    ]);
}

fn load_parameters<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<u32> {
    let array = linker.classes.load("[Ljava/lang/Class;")?;
    code.push(W::LocalGet(0));
    parameters_from_receiver(class, array, code);
    Ok(array)
}

fn hash_code<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INDEX: u32 = 1;
    const HASH: u32 = 2;
    let method = MethodRef {
        class: "java/lang/Class".into(),
        name: "hashCode".into(),
        descriptor: "()I".into(),
    };
    let hash = linker.virtual_call(class, &method, false)?.0;
    load(class, RETURN, code);
    code.extend([W::Call(hash), W::I32Const(31), W::I32Add, W::LocalSet(HASH)]);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
    ]);
    let array = load_parameters(class, linker, code)?;
    code.extend([
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(HASH),
        W::I32Const(31),
        W::I32Mul,
    ]);
    load_parameters(class, linker, code)?;
    code.extend([
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::Call(hash),
        W::I32Add,
        W::LocalSet(HASH),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(HASH),
    ]);
    Ok(vec![ValType::I32, ValType::I32])
}

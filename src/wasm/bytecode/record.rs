//! Ahead-of-time linkage for the ObjectMethods bootstrap used by Java records.

use std::io::{Read, Seek};

use anyhow::{Context, Result, bail, ensure};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ClassFile, DynamicCall, Literal, MethodHandle, MethodRef};

use super::{
    Body, Signature,
    boxing::Primitive,
    concat::{self, Argument},
    documents::{nonnull, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    link::{FieldSlot, Linker},
    reflection::Type,
};

const OWNER: &str = "java/lang/runtime/ObjectMethods";
pub(super) const BOOTSTRAP: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/TypeDescriptor;Ljava/lang/Class;Ljava/lang/String;[Ljava/lang/invoke/MethodHandle;)Ljava/lang/Object;";

pub(super) fn is_bootstrap(site: &DynamicCall<'_>, release: u16) -> bool {
    let bootstrap = &site.bootstrap;
    site.handle_kind == 6
        && !site.interface
        && bootstrap.class == OWNER
        && Builtin::Language(super::language::Class::ObjectMethods).available(release)
        && matches!(
            (bootstrap.name.as_str(), bootstrap.descriptor.as_str()),
            ("bootstrap", BOOTSTRAP)
        )
}

// Only lower a fully static recipe. Computed constants may execute user
// code, and invalid recipes must fail at first invocation, not at link time.
pub(super) fn requires_resolution(file: &ClassFile, site: &DynamicCall<'_>) -> bool {
    let [owner, labels, getters @ ..] = site.arguments else {
        return true;
    };
    let (Ok(name), Ok(Literal::String(names))) = (file.class_ref(*owner), file.literal(*labels)) else {
        return true;
    };
    let expected = match site.name.as_str() {
        "equals" => format!("(L{name};Ljava/lang/Object;)Z"),
        "hashCode" => format!("(L{name};)I"),
        "toString" if component_names(&names).len() == getters.len() => {
            format!("(L{name};)Ljava/lang/String;")
        }
        _ => return true,
    };
    if site.descriptor != expected {
        return true;
    }
    getters.iter().any(|&index| {
        let Ok(handle) = file.method_handle(index) else {
            return true;
        };
        let target = &handle.target;
        match handle.kind {
            1 => target.class != name,
            5 | 7 | 9 => target.class != name || !target.descriptor.starts_with("()")
                || target.descriptor.ends_with('V'),
            6 => !target.descriptor.starts_with(&format!("(L{name};)"))
                || target.descriptor.ends_with('V'),
            _ => true,
        }
    })
}

fn component_names(names: &[u16]) -> Vec<&[u16]> {
    let mut names: Vec<_> = names.split(|&unit| unit == u16::from(b';')).collect();
    while names.last().is_some_and(|name| name.is_empty()) {
        names.pop();
    }
    names
}

pub(super) fn compile<R: Read + Seek>(
    caller: u32,
    file: &ClassFile,
    site: &DynamicCall<'_>,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    debug_assert!(is_bootstrap(site, linker.classes.target_release()));
    let name = file.class_ref(site.arguments[0])?;
    let Literal::String(names) = file.literal(site.arguments[1])? else {
        bail!("ObjectMethods component names must be a string");
    };
    let record = linker.classes.load(&name)?;
    let signature = linker.signature(&site.descriptor)?;
    let caller_site = MethodRef {
        class: file.name.clone(),
        name: site.name.clone(),
        descriptor: site.descriptor.clone(),
    };
    let getters = site.arguments[2..]
        .iter()
        .map(|&constant| {
            let handle = file.method_handle(constant)?;
            Getter::link(caller, record, &caller_site, handle, linker)
        })
        .collect::<Result<Vec<_>>>()?;
    let body = match site.name.as_str() {
        "equals" => equals(record, caller, &getters, linker)?,
        "hashCode" => hash_code(caller, &getters, linker)?,
        "toString" => {
            let simple = linker.classes.file(record).map_or_else(
                || name.rsplit('/').next().unwrap_or(&name).to_owned(),
                |class| class.simple_name.clone(),
            );
            to_string(&simple, &names, &getters, linker)?
        }
        _ => unreachable!("checked ObjectMethods bootstrap name"),
    };
    Ok((signature, body))
}

enum Target {
    Field(FieldSlot),
    Call(u32),
}

struct Getter {
    target: Target,
    result: Type,
}

impl Getter {
    fn link<R: Read + Seek>(
        caller: u32,
        record: u32,
        site: &MethodRef,
        handle: MethodHandle,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let target = &handle.target;
        let (get, mut descriptor) = match handle.kind {
            1 => {
                let slot = linker.field(caller, site, target, false, false)?;
                ensure!(
                    slot.receiver == record,
                    "ObjectMethods field getter receiver type"
                );
                (Target::Field(slot), target.descriptor.as_str())
            }
            5 | 7 | 9 => {
                ensure!(
                    linker.classes.load(&target.class)? == record,
                    "ObjectMethods getter receiver type"
                );
                let descriptor = target
                    .descriptor
                    .strip_prefix("()")
                    .context("ObjectMethods instance getter must take no arguments")?;
                let function = if handle.kind == 7 {
                    linker.special_call(caller, target, handle.interface)?.0
                } else {
                    linker.virtual_call(caller, target, handle.interface)?.0
                };
                (Target::Call(function), descriptor)
            }
            6 => {
                let (parameters, result) = target
                    .descriptor
                    .strip_prefix('(')
                    .and_then(|descriptor| descriptor.split_once(')'))
                    .context("ObjectMethods static getter descriptor")?;
                ensure!(
                    parameters == format!("L{};", linker.classes.name(record)),
                    "ObjectMethods static getter must take one receiver argument"
                );
                (
                    Target::Call(linker.call(caller, target, handle.interface)?),
                    result,
                )
            }
            kind => bail!("unsupported ObjectMethods getter handle kind {kind}"),
        };
        let result = Type::parse(&mut descriptor, linker)?;
        ensure!(
            descriptor.is_empty() && result.value().is_some(),
            "ObjectMethods getter must return a value"
        );
        Ok(Self {
            target: get,
            result,
        })
    }

    fn emit<R: Read + Seek>(
        &self,
        receiver: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        match &self.target {
            Target::Field(slot) => {
                nonnull(receiver, linker, code);
                code.extend([
                    W::LocalGet(receiver),
                    W::RefCastNonNull(HeapType::Concrete(slot.owner)),
                    W::StructGet {
                        struct_type_index: slot.owner,
                        field_index: slot.index,
                    },
                ]);
            }
            Target::Call(function) => code.extend([W::LocalGet(receiver), W::Call(*function)]),
        }
    }
}

fn equals<R: Read + Seek>(
    record: u32,
    caller: u32,
    getters: &[Getter],
    linker: &mut Linker<R>,
) -> Result<Body> {
    let mut code = vec![
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(record)),
    ];
    return_false_if_zero(&mut code);
    // ObjectMethods guards the comparison of each previous component with
    // the newly added comparison, so the last getter is evaluated first.
    for getter in getters.iter().rev() {
        getter.emit(0, linker, &mut code);
        getter.emit(1, linker, &mut code);
        match getter.result {
            Type::Reference(_) => code.push(W::Call(linker.call(
                caller,
                &MethodRef {
                    class: Builtin::Objects.name().into(),
                    name: "equals".into(),
                    descriptor: "(Ljava/lang/Object;Ljava/lang/Object;)Z".into(),
                },
                false,
            )?)),
            Type::Primitive(kind @ (Primitive::Float | Primitive::Double)) => {
                let descriptor = kind.descriptor();
                let compare = linker.call(
                    caller,
                    &MethodRef {
                        class: kind.wrapper().into(),
                        name: "compare".into(),
                        descriptor: format!("({descriptor}{descriptor})I"),
                    },
                    false,
                )?;
                code.extend([W::Call(compare), W::I32Eqz]);
            }
            Type::Primitive(Primitive::Long) => code.push(W::I64Eq),
            Type::Primitive(_) => code.push(W::I32Eq),
        }
        return_false_if_zero(&mut code);
    }
    code.extend([W::I32Const(1), W::End]);
    Ok(Body::new([], code))
}

fn return_false_if_zero(code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
}

fn hash_code<R: Read + Seek>(
    caller: u32,
    getters: &[Getter],
    linker: &mut Linker<R>,
) -> Result<Body> {
    let mut code = vec![W::I32Const(0)];
    let mut reference = false;
    for getter in getters {
        code.extend([W::I32Const(31), W::I32Mul]);
        getter.emit(0, linker, &mut code);
        match getter.result {
            Type::Primitive(kind) => {
                let hash = linker.call(
                    caller,
                    &MethodRef {
                        class: kind.wrapper().into(),
                        name: "hashCode".into(),
                        descriptor: format!("({})I", kind.descriptor()),
                    },
                    false,
                )?;
                code.push(W::Call(hash));
            }
            Type::Reference(_) => {
                reference = true;
                let hash = virtual_call(Builtin::Object, "hashCode", "()I", linker)?;
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                    W::LocalGet(1),
                    W::Call(hash),
                    W::End,
                ]);
            }
        }
        code.push(W::I32Add);
    }
    code.push(W::End);
    Ok(Body::new(reference.then_some(PAYLOAD), code))
}

fn to_string<R: Read + Seek>(
    simple_name: &str,
    names: &[u16],
    getters: &[Getter],
    linker: &mut Linker<R>,
) -> Result<Body> {
    let names = component_names(names);
    ensure!(
        names.len() == getters.len(),
        "ObjectMethods component name and getter counts differ"
    );
    if getters.is_empty() {
        return Ok(Body::new(
            [],
            vec![
                W::Call(concat::word(&format!("{simple_name}[]"), linker)),
                W::End,
            ],
        ));
    }
    let mut input = concat::Input {
        first: 1,
        ..Default::default()
    };
    let mut arguments = Vec::new();
    let mut literals = Vec::new();
    let string = linker.runtime_string();
    for (index, (name, getter)) in names.iter().zip(getters).enumerate() {
        let mut literal: Vec<_> = if index == 0 {
            simple_name
                .encode_utf16()
                .chain([u16::from(b'[')])
                .collect()
        } else {
            vec![u16::from(b','), u16::from(b' ')]
        };
        literal.extend_from_slice(name);
        literal.push(u16::from(b'='));
        literals.push(literal);
        arguments.push(match getter.result {
            Type::Reference(class) if class == string => Argument::String,
            Type::Reference(_) => Argument::Object,
            Type::Primitive(kind) => Argument::Primitive(kind),
        });
        let kind = getter.result.value().expect("validated getter result");
        input.locals.push(kind.wasm());
        getter.emit(0, linker, &mut input.code);
        input.code.push(W::LocalSet(input.first + index as u32));
    }
    literals.push(vec![u16::from(b']')]);
    concat::interpolate(arguments, literals, input, linker)
}

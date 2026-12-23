//! Ahead-of-time linkage for the ObjectMethods bootstrap used by Java records.

use std::io::{Read, Seek};

use anyhow::{Context, Result, bail, ensure};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{
    ClassFile, DynamicCall, Literal, MethodHandle, MethodRef, PRIVATE, STATIC,
};

use super::{
    Body, Signature, Value,
    boxing::Primitive,
    concat::{self, Argument},
    documents::{nonnull, virtual_call},
    exceptions::{self, Builtin, LinkageFailure, PAYLOAD},
    link::{FieldSlot, Linker, NULL_REF},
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
    let (Ok(name), Ok(Literal::String(names))) = (file.class_ref(*owner), file.literal(*labels))
    else {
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
            5 | 7 | 9 => {
                target.class != name
                    || !target.descriptor.starts_with("()")
                    || target.descriptor.ends_with('V')
            }
            6 => {
                !target.descriptor.starts_with(&format!("(L{name};)"))
                    || target.descriptor.ends_with('V')
            }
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
    let mut checks = Vec::new();
    let mut getters = Vec::with_capacity(site.arguments.len() - 2);
    for &constant in &site.arguments[2..] {
        let (handle, class_index) = file.method_handle_with_class(constant)?;
        linker.begin_module_reference(caller, class_index);
        let linked = Getter::link(caller, record, &caller_site, &handle, linker);
        checks.extend(linker.finish_module_operand().into_iter().map(W::Call));
        match linked {
            Ok(getter) => getters.push(getter),
            Err(mut error) => {
                use crate::wasm::dynamic_class::InvocationKind;
                if handle.kind == 1
                    && let Some(failure) = error.downcast_ref::<LinkageFailure>()
                    && let Some(body) = field_access_error(
                        caller,
                        record,
                        &handle.target,
                        failure,
                        &signature,
                        linker,
                        &mut checks,
                    )?
                {
                    return Ok((signature, body));
                }
                let invocation = match handle.kind {
                    5 => Some(InvocationKind::Virtual),
                    6 => Some(InvocationKind::Static),
                    7 => Some(InvocationKind::Special),
                    9 => Some(InvocationKind::Interface),
                    _ => None,
                };
                if let Some(kind) = invocation {
                    linker.invocation_error_message(
                        &handle.target,
                        kind,
                        handle.interface,
                        &mut error,
                    );
                }
                // A replaced dependency can invalidate a getter without
                // preventing unrelated methods on the caller from running.
                super::lower::emit_resolution_error(
                    linker,
                    error,
                    Some((caller, &handle.target.class)),
                    0,
                    signature.result,
                    true,
                    &mut checks,
                )?;
                checks.push(W::End);
                return Ok((signature, Body::new([], checks)));
            }
        }
    }
    let mut body = match site.name.as_str() {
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
    body.prepend(checks);
    Ok((signature, body))
}

// MethodHandles.Lookup rejects an inaccessible getter before the record
// factory runs. The first resolution retains the checked exception as cause.
fn field_access_error<R: Read + Seek>(
    caller: u32,
    owner: u32,
    target: &MethodRef,
    failure: &LinkageFailure,
    signature: &Signature,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Option<Body>> {
    let Some(file) = linker.classes.file(owner) else {
        return Ok(None);
    };
    let Some(field) = file
        .fields
        .iter()
        .find(|f| f.name == target.name && f.descriptor == target.descriptor)
    else {
        return Ok(None);
    };
    let reason = match failure.class {
        Builtin::IncompatibleClassChangeError if field.access & STATIC != 0 => {
            "expected a non-static field"
        }
        Builtin::IllegalAccessError if field.access & PRIVATE != 0 => "member is private",
        _ => return Ok(None),
    };
    let operation = if field.access & STATIC != 0 {
        "getStatic"
    } else {
        "getField"
    };
    let descriptor = linker.classes.original_descriptor(&target.descriptor);
    let ty = if descriptor.starts_with('[') {
        descriptor.replace('/', ".")
    } else {
        super::link::native_type_name(&mut descriptor.as_ref())?
    };
    let prefix = format!(
        "{reason}: {}.{}/{ty}/{operation}, from class {} (",
        linker.classes.binary_name(owner),
        target.name,
        linker.classes.binary_name(caller),
    );
    let detail = signature.params.len() as u32;
    let cause = detail + 1;
    let seen = linker.global(Value::Int);
    let module = Builtin::Language(super::language::Class::Module);
    code.extend([
        W::Call(concat::word(&prefix, linker)),
        W::Call(linker.class_mirror(caller).1),
        W::Call(virtual_call(
            Builtin::Class,
            "getModule",
            "()Ljava/lang/Module;",
            linker,
        )?),
        W::Call(virtual_call(
            module,
            "toString",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::Call(concat::word(")", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(detail),
        W::GlobalGet(seen),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::GlobalSet(seen),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalAccessException),
        W::RefNull(NULL_REF),
        W::LocalGet(detail),
        false,
    ));
    code.extend([W::LocalSet(cause), W::End]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalAccessError),
        W::LocalGet(cause),
        W::LocalGet(detail),
        true,
    ));
    code.extend([W::Throw(exceptions::TAG), W::End]);
    Ok(Some(Body::new([PAYLOAD; 2], std::mem::take(code))))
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
        handle: &MethodHandle,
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

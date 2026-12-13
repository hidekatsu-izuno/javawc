//! Resolution of dynamic constants in an archive's constant pool.

mod bootstrap;
pub(super) mod cast;
mod collector;
mod field;

use std::{
    collections::HashSet,
    io::{Read, Seek},
};

use anyhow::{Context, Result, bail, ensure};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{
    ClassFile, DynamicCall, FieldRef, Literal, MethodHandle, MethodRef, Number,
};

use super::{
    Body, Signature, Value,
    boxing::{self, Primitive},
    classes::Classes,
    documents,
    exceptions::{self, Builtin, LinkageFailure, PAYLOAD, TAG},
    field_type, language,
    link::{CONSTRUCTOR, Linker, NULL_REF},
    reflection::Type,
};

const OWNER: &str = "java/lang/invoke/ConstantBootstraps";
const OBJECT_BOOTSTRAP: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/Object;";
const CLASS_BOOTSTRAP: &str =
    "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/Class;";
const ENUM_BOOTSTRAP: &str =
    "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/Enum;";
const DECLARED_FIELD_BOOTSTRAP: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/Class;Ljava/lang/Class;)Ljava/lang/Object;";
const INVOKE_BOOTSTRAP: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/Class;Ljava/lang/invoke/MethodHandle;[Ljava/lang/Object;)Ljava/lang/Object;";
const VAR_ARRAY_BOOTSTRAP: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/Class;Ljava/lang/Class;)Ljava/lang/invoke/VarHandle;";
const VAR_FIELD_BOOTSTRAP: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/Class;Ljava/lang/Class;Ljava/lang/Class;)Ljava/lang/invoke/VarHandle;";
const CAST_BOOTSTRAP: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/Class;Ljava/lang/Object;)Ljava/lang/Object;";
const CLASS: &str = "Ljava/lang/Class;";
const VOID: Type = Type::Primitive(Primitive::Void);
const TEMPORARY: u32 = 0;
const RESULT: u32 = 1;

#[derive(Default)]
struct Resolution {
    code: Vec<W<'static>>,
    locals: Vec<ValType>,
}

impl Resolution {
    fn save(&mut self, kind: Type) -> u32 {
        let index = RESULT + 1 + self.locals.len() as u32;
        self.locals.push(kind.value().unwrap().wasm());
        self.code.push(W::LocalSet(index));
        index
    }

    fn save_arguments(&mut self, arguments: &[Type]) -> Vec<u32> {
        let mut locals: Vec<_> = arguments
            .iter()
            .rev()
            .map(|&kind| self.save(kind))
            .collect();
        locals.reverse();
        locals
    }
}

pub(super) fn compile<R: Read + Seek>(
    caller: u32,
    index: u16,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let file = linker
        .classes
        .file(caller)
        .context("missing dynamic constant owner")?;
    let site = file
        .dynamic_constant(index)?
        .context("missing dynamic constant")?;
    let kind = field_type(&site.descriptor, |name| linker.classes.load(name))?;
    let signature = Signature {
        params: Vec::new(),
        result: Some(kind),
    };
    let mut resolution = Resolution::default();
    let result = if let Value::Ref(class) = kind
        && let Err(error) = linker.check_class_access(caller, class)
    {
        Err(error)
    } else {
        emit(caller, index, &file, &site, kind, linker, &mut resolution)
    };
    finish(kind, signature, site, resolution, result, linker)
}

pub(super) fn bootstrap_site<R: Read + Seek>(
    caller: u32,
    index: u16,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let file = linker
        .classes
        .file(caller)
        .context("missing invokedynamic caller")?;
    let site = file.dynamic_call(index)?;
    if super::concat::is_bootstrap(&site) {
        let array = linker.classes.load("[Ljava/lang/String;")?;
        let kind = Value::Ref(array);
        let signature = Signature {
            params: vec![],
            result: Some(kind),
        };
        let mut resolution = Resolution::default();
        let result = concat_constants(caller, &file, &site, array, linker, &mut resolution);
        return finish(kind, signature, site, resolution, result, linker);
    }
    let kind = Value::Ref(linker.classes.load_builtin(language::call_site::BASE));
    let signature = Signature {
        params: vec![],
        result: Some(kind),
    };
    let mut resolution = Resolution::default();
    let result = bootstrap::emit(caller, &file, &site, linker, &mut resolution, true).map(|_| true);
    finish(kind, signature, site, resolution, result, linker)
}

// Resolve every bootstrap argument before running user toString methods.
// The cached value belongs to the instruction, while nested dynamic constants
// retain the independent resolution state of their constant pool entries.
fn concat_constants<R: Read + Seek>(
    caller: u32,
    file: &ClassFile,
    site: &DynamicCall<'_>,
    array: u32,
    linker: &mut Linker<R>,
    resolution: &mut Resolution,
) -> Result<bool> {
    let params = linker.signature(&site.descriptor)?.params.len();
    let computed = super::concat::runtime_pattern(file, site, params)?;
    let staged = stage_arguments(
        caller,
        file,
        &site.arguments[usize::from(!computed)..],
        linker,
        resolution,
    )?;
    let constants = if computed {
        let (local, ty) = staged[0];
        let string = linker.runtime_string();
        resolution.code.push(W::LocalGet(local));
        adapt_argument(ty, Type::Reference(string), linker, &mut resolution.code)?;
        resolution.code.push(W::LocalSet(TEMPORARY));
        documents::nonnull(TEMPORARY, linker, &mut resolution.code);
        &staged[1..]
    } else {
        &staged[..]
    };
    let code = &mut resolution.code;
    for &(local, ty) in constants {
        if matches!(ty, Type::Reference(_)) {
            documents::nonnull(local, linker, code);
        }
    }
    if computed {
        let first = RESULT + 1 + resolution.locals.len() as u32;
        resolution.locals.extend(super::concat::pattern::validate(
            TEMPORARY,
            first,
            params,
            constants.len(),
            linker,
            code,
        )?);
        code.push(W::LocalGet(TEMPORARY));
    }
    let render = linker.object_to_string()?;
    for &(local, ty) in constants {
        code.push(W::LocalGet(local));
        adapt_argument(ty, Type::Reference(super::classes::OBJECT), linker, code)?;
        code.push(W::Call(render));
    }
    code.push(W::ArrayNewFixed {
        array_type_index: array,
        array_size: staged.len() as u32,
    });
    Ok(true)
}

pub(super) fn invoke_site<R: Read + Seek>(
    caller: u32,
    site: &DynamicCall<'_>,
    resolve: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let signature = linker.signature(&site.descriptor)?;
    let target = MethodRef {
        class: language::method_handle::HANDLE.name().into(),
        name: "invokeExact".into(),
        descriptor: site.descriptor.clone(),
    };
    let invoke = linker.virtual_call(caller, &target, false)?.0;
    let mut code = vec![
        W::Call(resolve),
        W::Call(language::call_site::get_target(linker)?),
    ];
    code.extend((0..signature.params.len() as u32).map(W::LocalGet));
    code.extend([W::Call(invoke), W::End]);
    Ok((signature, Body::new([], code)))
}

fn finish<R: Read + Seek>(
    kind: Value,
    signature: Signature,
    site: DynamicCall<'_>,
    mut resolution: Resolution,
    result: Result<bool>,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let cache = match result {
        Ok(cache) => cache,
        Err(error) => {
            let failure = error.downcast::<LinkageFailure>()?;
            let class = linker.exception(failure.class);
            let code = &mut resolution.code;
            code.clear();
            if let Some(message) = failure.message {
                let text = super::concat::word(&message, linker);
                exceptions::throw_new_with_message(class, W::Call(text), code);
            } else {
                code.extend(exceptions::throw_new(class));
            }
            true
        }
    };
    let body = if cache {
        cached(kind, &site, resolution, linker)
    } else {
        resolution.code.push(W::End);
        Body::new([], resolution.code)
    };
    Ok((signature, body))
}

fn emit<R: Read + Seek>(
    caller: u32,
    index: u16,
    file: &ClassFile,
    site: &DynamicCall<'_>,
    kind: Value,
    linker: &mut Linker<R>,
    resolution: &mut Resolution,
) -> Result<bool> {
    let bootstrap = &site.bootstrap;
    if bootstrap.class != OWNER {
        check_arguments(file, index)?;
        bootstrap::emit(caller, file, site, linker, resolution, false)?;
        return Ok(true);
    }
    ensure!(
        site.handle_kind == 6 && !site.interface,
        "unsupported dynamic constant bootstrap {}.{}{}",
        bootstrap.class,
        bootstrap.name,
        bootstrap.descriptor
    );
    let code = &mut resolution.code;
    match (
        bootstrap.name.as_str(),
        bootstrap.descriptor.as_str(),
        site.arguments,
    ) {
        ("nullConstant", OBJECT_BOOTSTRAP, []) => {
            if !kind.is_reference() {
                return Err(LinkageFailure::with_message(
                    Builtin::IllegalArgumentException,
                    format_args!(
                        "not reference: {}",
                        Primitive::of(site.descriptor.as_bytes()[0]).unwrap().name()
                    ),
                )
                .into());
            }
            code.push(W::RefNull(NULL_REF));
            Ok(false)
        }
        ("primitiveClass", CLASS_BOOTSTRAP, []) => {
            let [name] = site.name.as_bytes() else {
                return Err(LinkageFailure::with_message(
                    Builtin::IllegalArgumentException,
                    format_args!("not primitive: {}", site.name),
                )
                .into());
            };
            let Some(primitive) = Primitive::of(*name).filter(|_| site.descriptor == CLASS) else {
                return Err(LinkageFailure::new(
                    Builtin::IllegalArgumentException,
                    format_args!("invalid primitive class constant"),
                )
                .into());
            };
            code.push(W::Call(linker.primitive_mirror(primitive).1));
            Ok(false)
        }
        ("enumConstant", ENUM_BOOTSTRAP, []) => {
            let Value::Ref(class) = kind else {
                return Err(LinkageFailure::new(
                    Builtin::IllegalArgumentException,
                    format_args!("enumConstant requires an enum class"),
                )
                .into());
            };
            let target = MethodRef {
                class: "java/lang/Enum".into(),
                name: "valueOf".into(),
                descriptor: "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;".into(),
            };
            code.extend([
                W::Call(linker.class_mirror(class).1),
                W::Call(super::concat::word(&site.name, linker)),
                W::Call(linker.call(caller, &target, false)?),
            ]);
            Ok(true)
        }
        ("getStaticFinal", OBJECT_BOOTSTRAP, []) => {
            let declaring = match kind {
                Value::Ref(class) => linker.classes.name(class),
                _ => Primitive::of(site.descriptor.as_bytes()[0])
                    .unwrap()
                    .wrapper(),
            }
            .to_owned();
            static_final(caller, site, declaring, linker, code)?;
            Ok(true)
        }
        ("getStaticFinal", DECLARED_FIELD_BOOTSTRAP, [declaring]) => {
            static_final(caller, site, file.class_ref(*declaring)?, linker, code)?;
            Ok(true)
        }
        ("arrayVarHandle", VAR_ARRAY_BOOTSTRAP, [array]) => {
            check_arguments(file, index)?;
            let source = argument(caller, file, *array, linker, code)?;
            let class = Type::Reference(linker.classes.load_builtin(Builtin::Class));
            adapt_argument(source, class, linker, code)?;
            if site.descriptor == "Ljava/lang/invoke/VarHandle;" {
                let factory = MethodRef {
                    class: "java/lang/invoke/MethodHandles".into(),
                    name: "arrayElementVarHandle".into(),
                    descriptor: language::var_handle::ARRAY_FACTORY.into(),
                };
                code.push(W::Call(linker.call(caller, &factory, false)?));
            } else {
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IllegalArgumentException),
                ));
            }
            Ok(true)
        }
        ("fieldVarHandle" | "staticFieldVarHandle", VAR_FIELD_BOOTSTRAP, [owner, field]) => {
            check_arguments(file, index)?;
            field_variable(caller, file, site, [*owner, *field], linker, resolution)?;
            Ok(true)
        }
        ("invoke", INVOKE_BOOTSTRAP, [handle, arguments @ ..]) => {
            check_arguments(file, index)?;
            invoke(caller, file, site, *handle, arguments, linker, resolution)?;
            Ok(true)
        }
        ("explicitCast", CAST_BOOTSTRAP, [input]) if linker.classes.target_release() >= 15 => {
            check_arguments(file, index)?;
            let source = argument(caller, file, *input, linker, code)?;
            let target = Type::parse(&mut site.descriptor.as_str(), linker)?;
            match target {
                Type::Primitive(primitive) => cast::primitive(source, primitive, linker, code),
                Type::Reference(_) => adapt_argument(source, target, linker, code)?,
            }
            Ok(true)
        }
        _ => bail!(
            "unsupported dynamic constant bootstrap {}{}",
            bootstrap.name,
            bootstrap.descriptor
        ),
    }
}

fn field_variable<R: Read + Seek>(
    caller: u32,
    file: &ClassFile,
    site: &DynamicCall<'_>,
    [owner, field]: [u16; 2],
    linker: &mut Linker<R>,
    resolution: &mut Resolution,
) -> Result<()> {
    let class = Type::Reference(linker.classes.load_builtin(Builtin::Class));
    let hint = if file.dynamic_constant(owner)?.is_none()
        && let Ok(Literal::Class(name)) = file.literal(owner)
    {
        Some(super::reflection::Hint::ClassLiteral(
            linker.cast_target(caller, &name)?,
        ))
    } else {
        None
    };
    let source = argument(caller, file, owner, linker, &mut resolution.code)?;
    adapt_argument(source, class, linker, &mut resolution.code)?;
    let owner = resolution.save(class);
    let source = argument(caller, file, field, linker, &mut resolution.code)?;
    adapt_argument(source, class, linker, &mut resolution.code)?;
    let field = resolution.save(class);
    let code = &mut resolution.code;
    if site.descriptor != "Ljava/lang/invoke/VarHandle;" {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalArgumentException),
        ));
        return Ok(());
    }
    let target = MethodRef {
        class: language::lookup::BUILTIN.name().into(),
        name: if site.bootstrap.name == "fieldVarHandle" {
            "findVarHandle"
        } else {
            "findStaticVarHandle"
        }
        .into(),
        descriptor: language::var_handle::fields::FIND.into(),
    };
    let (find, _) =
        linker.virtual_call_with_hints(caller, &target, false, None, [hint, None, None])?;
    code.push(W::Block(BlockType::Result(PAYLOAD)));
    exceptions::open_catch(code);
    language::lookup::original(caller, linker, code);
    code.extend([
        W::LocalGet(owner),
        W::Call(super::concat::word(&site.name, linker)),
        W::LocalGet(field),
        W::Call(find),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    // ConstantBootstraps translates checked lookup failures to linkage errors.
    code.push(W::LocalSet(TEMPORARY));
    let throwable = linker.classes.load_builtin(Builtin::Throwable);
    let missing = linker.classes.load_builtin(Builtin::NoSuchFieldException);
    let denied = linker.classes.load_builtin(Builtin::IllegalAccessException);
    code.extend([
        W::LocalGet(TEMPORARY),
        W::RefTestNonNull(HeapType::Concrete(missing)),
        W::If(BlockType::Empty),
    ]);
    // HotSpot exposes the underlying NoSuchFieldError without a checked cause.
    if linker.classes.target_release() >= 21 {
        let name = documents::virtual_call(
            Builtin::Class,
            "getTypeName",
            "()Ljava/lang/String;",
            linker,
        )?;
        code.extend([
            W::Call(super::concat::word("Class ", linker)),
            W::LocalGet(owner),
            W::Call(name),
            W::Call(super::concat::word(" does not have member field '", linker)),
            W::LocalGet(field),
            W::Call(name),
            W::Call(super::concat::word(&format!(" {}'", site.name), linker)),
            W::Call(linker.concatenate_strings(5)),
        ]);
    } else {
        code.push(W::Call(super::concat::word(&site.name, linker)));
    }
    code.push(W::LocalSet(RESULT));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NoSuchFieldError),
        W::LocalGet(RESULT),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(TEMPORARY),
        W::RefTestNonNull(HeapType::Concrete(denied)),
        W::If(BlockType::Empty),
        W::LocalGet(TEMPORARY),
        W::RefCastNonNull(HeapType::Concrete(throwable)),
        W::StructGet {
            struct_type_index: throwable,
            field_index: exceptions::DETAIL_FIELD,
        },
        W::LocalSet(RESULT),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalAccessError),
        W::LocalGet(TEMPORARY),
        W::LocalGet(RESULT),
        true,
    ));
    code.extend([
        W::Throw(TAG),
        W::End,
        W::LocalGet(TEMPORARY),
        W::Throw(TAG),
        W::End,
    ]);
    Ok(())
}

fn static_final<R: Read + Seek>(
    caller: u32,
    site: &DynamicCall<'_>,
    class: String,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let field = FieldRef {
        class,
        name: site.name.clone(),
        descriptor: site.descriptor.clone(),
    };
    let slot = linker.constant_field(caller, &field, true)?;
    ensure!(
        slot.is_final,
        LinkageFailure::with_message(
            Builtin::IncompatibleClassChangeError,
            format_args!("not a final field: {}", field.name)
        )
    );
    code.extend([
        W::Call(linker.initialize(slot.owner)),
        W::GlobalGet(slot.index),
    ]);
    Ok(())
}

fn check_arguments(file: &ClassFile, root: u16) -> Result<()> {
    let mut pending = vec![(root, false)];
    let mut active = HashSet::new();
    let mut visited = HashSet::new();
    while let Some((index, children_visited)) = pending.pop() {
        if children_visited {
            active.remove(&index);
            visited.insert(index);
        } else if !visited.contains(&index)
            && let Some(constant) = file.dynamic_constant(index)?
        {
            ensure!(
                active.insert(index),
                "cyclic dynamic constant bootstrap arguments"
            );
            pending.push((index, true));
            pending.extend(
                constant
                    .arguments
                    .iter()
                    .rev()
                    .map(|&argument| (argument, false)),
            );
        }
    }
    Ok(())
}

enum Invocation {
    Field(field::Field),
    Call(u32),
    Special(u32),
    Construct {
        class: u32,
        initialize: u32,
        constructor: Option<u32>,
    },
}

fn invoke<R: Read + Seek>(
    caller: u32,
    file: &ClassFile,
    site: &DynamicCall<'_>,
    handle: u16,
    arguments: &[u16],
    linker: &mut Linker<R>,
    resolution: &mut Resolution,
) -> Result<()> {
    let handle = file.method_handle(handle)?;
    let call = match MethodCall::resolve(caller, &handle, linker) {
        Ok(call) => call,
        Err(error) if handle.kind <= 4 && illegal_field_access(&error) => {
            throw_field_access(linker, &mut resolution.code);
            return Ok(());
        }
        Err(error) => return Err(error),
    };
    let loaded = stage_arguments(caller, file, arguments, linker, resolution)?;
    let result = call.result;
    let Some(to) = check_result(site, &call, linker, &mut resolution.code)? else {
        return Ok(());
    };
    if !call.check_arity(loaded.len(), &[], linker, &mut resolution.code) {
        return Ok(());
    }
    call.emit(&loaded, linker, resolution)?;
    adapt_result(result, to, linker, &mut resolution.code)
}

enum RequestedType {
    Result(Type),
    Arguments(Vec<&'static str>),
}

struct MethodCall {
    invocation: Invocation,
    parameters: Vec<Type>,
    result: Type,
    collector: Option<collector::Collector>,
}

impl MethodCall {
    fn resolve<R: Read + Seek>(
        caller: u32,
        handle: &MethodHandle,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        if handle.kind <= 4 {
            return field::resolve(caller, handle, linker);
        }
        let target = &handle.target;
        ensure!(
            (target.name == CONSTRUCTOR) == (handle.kind == 8),
            "invalid dynamic constant constructor handle"
        );
        let (mut remaining, mut source) = target
            .descriptor
            .strip_prefix('(')
            .and_then(|descriptor| descriptor.split_once(')'))
            .context("invalid dynamic constant method handle descriptor")?;
        let (invocation, receiver, varargs) = resolve_invocation(caller, handle, linker)?;
        let mut parameters: Vec<_> = receiver.into_iter().collect();
        while !remaining.is_empty() {
            let expected = Type::parse(&mut remaining, linker)?;
            ensure!(expected != VOID, "void dynamic constant method parameter");
            parameters.push(expected);
        }
        let collector = varargs
            .then(|| collector::Collector::new(parameters.last().copied(), linker))
            .transpose()?;
        let from = Type::parse(&mut source, linker)?;
        ensure!(
            source.is_empty(),
            "invalid dynamic constant method result descriptor"
        );
        let result = if let Invocation::Construct { class, .. } = invocation {
            ensure!(
                from == VOID,
                "constructor method handle must have a void descriptor result"
            );
            Type::Reference(class)
        } else {
            from
        };
        Ok(Self {
            invocation,
            parameters,
            result,
            collector,
        })
    }

    fn fixed_count(&self) -> usize {
        self.parameters.len() - usize::from(self.collector.is_some())
    }

    fn wrong_type<R: Read + Seek>(
        &self,
        target: RequestedType,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        let name = |ty: Type| match ty {
            Type::Primitive(p) => p.name().to_owned(),
            Type::Reference(id) => linker.classes.simple_name(id),
        };
        let message = if matches!(target, RequestedType::Arguments(_)) && self.collector.is_some() {
            "cannot build collector".to_owned()
        } else {
            let params = self
                .parameters
                .iter()
                .copied()
                .map(name)
                .collect::<Vec<_>>()
                .join(",");
            let requested = match target {
                RequestedType::Result(to) => format!("({params}){}", name(to)),
                RequestedType::Arguments(args) => format!("({})Object", args.join(",")),
            };
            format!(
                "cannot convert MethodHandle({params}){} to {requested}",
                name(self.result)
            )
        };
        exceptions::throw_new_with_message(
            linker.exception(Builtin::WrongMethodTypeException),
            W::Call(super::concat::word(&message, linker)),
            code,
        );
    }

    fn check_arity<R: Read + Seek>(
        &self,
        count: usize,
        prefix: &[&'static str],
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> bool {
        let valid =
            count == self.fixed_count() || self.collector.is_some() && count > self.fixed_count();
        if !valid {
            let mut args = vec!["Object"; count];
            args[..prefix.len()].copy_from_slice(prefix);
            self.wrong_type(RequestedType::Arguments(args), linker, code);
        }
        valid
    }

    fn emit<R: Read + Seek>(
        mut self,
        loaded: &[(u32, Type)],
        linker: &mut Linker<R>,
        resolution: &mut Resolution,
    ) -> Result<()> {
        let (fixed, tail) = loaded.split_at(self.fixed_count());
        // Constants resolve in pool argument order. The method handle adapter
        // then applies argument filters from right to left before invocation.
        let mut converted = Vec::with_capacity(self.parameters.len());
        if let Some(collector) = self.collector.take() {
            converted.push(collector.emit(tail, linker, resolution)?);
        }
        for (&(local, found), &expected) in fixed.iter().zip(&self.parameters).rev() {
            if found == expected {
                converted.push(local);
            } else {
                resolution.code.push(W::LocalGet(local));
                adapt_argument(found, expected, linker, &mut resolution.code)?;
                converted.push(resolution.save(expected));
            }
        }
        resolution
            .code
            .extend(converted.into_iter().rev().map(W::LocalGet));
        self.emit_target(linker, resolution);
        Ok(())
    }

    fn emit_target<R: Read + Seek>(self, linker: &mut Linker<R>, resolution: &mut Resolution) {
        match self.invocation {
            Invocation::Field(field) => field.emit(linker, resolution),
            Invocation::Call(function) => resolution.code.push(W::Call(function)),
            Invocation::Special(function) => {
                // Method handle argument conversions precede the receiver null check.
                let converted = resolution.save_arguments(&self.parameters[1..]);
                exceptions::check_nonnull(
                    &mut resolution.code,
                    TEMPORARY,
                    linker.exception(Builtin::NullPointerException),
                );
                resolution
                    .code
                    .extend(converted.into_iter().map(W::LocalGet));
                resolution.code.push(W::Call(function));
            }
            Invocation::Construct {
                class,
                initialize,
                constructor,
            } => {
                let converted = resolution.save_arguments(&self.parameters);
                resolution
                    .code
                    .extend([W::Call(initialize), W::StructNewDefault(class)]);
                if let Some(constructor) = constructor {
                    let object = resolution.save(self.result);
                    resolution.code.push(W::LocalGet(object));
                    resolution
                        .code
                        .extend(converted.into_iter().map(W::LocalGet));
                    resolution
                        .code
                        .extend([W::Call(constructor), W::LocalGet(object)]);
                }
            }
        }
    }
}

fn resolve_invocation<R: Read + Seek>(
    caller: u32,
    handle: &MethodHandle,
    linker: &mut Linker<R>,
) -> Result<(Invocation, Option<Type>, bool)> {
    let target = &handle.target;
    if handle.kind == 7 {
        let (function, varargs) =
            linker.constant_special_handle(caller, target, handle.interface)?;
        return Ok((
            Invocation::Special(function),
            Some(Type::Reference(caller)),
            varargs,
        ));
    }
    let (class, varargs) = linker.constant_handle_owner(caller, target, handle.interface)?;
    let (invocation, receiver) = match handle.kind {
        5 | 9 => {
            ensure!(
                handle.interface == (handle.kind == 9),
                "incorrect virtual method handle kind"
            );
            let (function, required) = linker.virtual_call(caller, target, handle.interface)?;
            let receiver = Type::Reference(if handle.interface { class } else { required });
            (Invocation::Call(function), Some(receiver))
        }
        6 => (
            Invocation::Call(linker.call(caller, target, handle.interface)?),
            None,
        ),
        8 => {
            ensure!(
                !handle.interface,
                "constructor method handle requires a class"
            );
            let class = linker.allocate(caller, &target.class)?;
            (
                Invocation::Construct {
                    class,
                    initialize: linker.initialize(class),
                    constructor: linker.construct(caller, target, class, class)?,
                },
                None,
            )
        }
        _ => unreachable!("validated method handle kind"),
    };
    Ok((invocation, receiver, varargs))
}

fn adapt_argument<R: Read + Seek>(
    from: Type,
    to: Type,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    match to {
        Type::Primitive(primitive) => {
            cast::argument(from, primitive, linker, code);
            Ok(())
        }
        Type::Reference(to) => {
            let from = match from {
                Type::Primitive(from) => {
                    code.push(W::Call(linker.wrapper_factory(from)));
                    linker.classes.load_builtin(Builtin::Wrapper(from))
                }
                Type::Reference(from) => from,
            };
            if !linker.classes.is_assignable(from, to) {
                code.extend([
                    W::LocalSet(TEMPORARY),
                    W::Call(linker.class_mirror(to).1),
                    W::LocalGet(TEMPORARY),
                    W::Call(super::documents::virtual_call(
                        Builtin::Class,
                        "cast",
                        "(Ljava/lang/Object;)Ljava/lang/Object;",
                        linker,
                    )?),
                ]);
            }
            Ok(())
        }
    }
}

fn stage_arguments<R: Read + Seek>(
    caller: u32,
    file: &ClassFile,
    arguments: &[u16],
    linker: &mut Linker<R>,
    resolution: &mut Resolution,
) -> Result<Vec<(u32, Type)>> {
    let mut loaded = Vec::with_capacity(arguments.len());
    for &index in arguments {
        let found = argument(caller, file, index, linker, &mut resolution.code)?;
        loaded.push((resolution.save(found), found));
    }
    Ok(loaded)
}

fn argument<R: Read + Seek>(
    caller: u32,
    file: &ClassFile,
    index: u16,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Type> {
    if let Some(constant) = file.dynamic_constant(index)? {
        let (_, resolve) = linker.dynamic_constant(caller, index)?;
        code.push(W::Call(resolve));
        return Type::parse(&mut constant.descriptor.as_str(), linker);
    }
    if file.is_method_handle_constant(index)? {
        let (Value::Ref(class), load) = linker.method_handle_literal(caller, index) else {
            unreachable!()
        };
        code.push(W::Call(load));
        return Ok(Type::Reference(class));
    }
    if let Some(descriptor) = file.method_type_constant(index)? {
        let class = linker
            .classes
            .load_builtin(super::language::method_type::BUILTIN);
        match linker.method_type_constant(caller, &descriptor) {
            Ok(function) => code.push(W::Call(function)),
            Err(error) => {
                super::lower::linkage_throw(linker, error, 0, Some(Value::Ref(class)), code)?
            }
        }
        return Ok(Type::Reference(class));
    }
    Ok(match file.literal(index)? {
        Literal::Number(number) => {
            let (_, instruction) = Value::literal(number);
            code.push(instruction);
            Type::Primitive(match number {
                Number::Int(_) => Primitive::Int,
                Number::Long(_) => Primitive::Long,
                Number::Float(_) => Primitive::Float,
                Number::Double(_) => Primitive::Double,
            })
        }
        Literal::String(units) => {
            let (Value::Ref(class), load) = linker.string_literal(&units) else {
                unreachable!()
            };
            code.push(W::Call(load));
            Type::Reference(class)
        }
        Literal::Class(name) => {
            let target = linker.cast_target(caller, &name)?;
            let (Value::Ref(class), load) = linker.class_mirror(target) else {
                unreachable!()
            };
            code.push(W::Call(load));
            Type::Reference(class)
        }
    })
}

fn check_result<R: Read + Seek>(
    site: &DynamicCall<'_>,
    call: &MethodCall,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Option<Type>> {
    let from = call.result;
    let mut descriptor = site.descriptor.as_str();
    let to = Type::parse(&mut descriptor, linker)?;
    ensure!(
        to != VOID && descriptor.is_empty(),
        "invalid dynamic constant result descriptor"
    );
    // ConstantBootstraps.invoke uses asType before it invokes the target handle.
    let valid = match (from, to) {
        (VOID, _) | (Type::Reference(_), Type::Reference(_)) => true,
        (Type::Primitive(from), Type::Primitive(to)) => from.widens_to(to),
        (Type::Primitive(from), Type::Reference(to)) => {
            let wrapper = linker.classes.load_builtin(Builtin::Wrapper(from));
            linker.classes.is_assignable(wrapper, to)
        }
        (Type::Reference(from), Type::Primitive(to)) => {
            let wrapper = linker.classes.load_builtin(Builtin::Wrapper(to));
            linker.classes.is_assignable(wrapper, from)
                || Primitive::by_wrapper(linker.classes.name(from)).is_some_and(|primitive| {
                    primitive != Primitive::Void && primitive.widens_to(to)
                })
        }
    };
    if !valid {
        call.wrong_type(RequestedType::Result(to), linker, code);
    }
    Ok(valid.then_some(to))
}

fn adapt_result<R: Read + Seek>(
    from: Type,
    to: Type,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if from == VOID {
        code.push(zero(to.value().unwrap()));
        Ok(())
    } else {
        adapt_argument(from, to, linker, code)
    }
}

fn zero(kind: Value) -> W<'static> {
    match kind {
        Value::Int => W::I32Const(0),
        Value::Long => W::I64Const(0),
        Value::Float => W::F32Const(0.0.into()),
        Value::Double => W::F64Const(0.0.into()),
        Value::Ref(_) => W::RefNull(NULL_REF),
        _ => unreachable!("expected a JVM field type"),
    }
}

fn cached<R: Read + Seek>(
    kind: Value,
    site: &DynamicCall<'_>,
    resolution: Resolution,
    linker: &mut Linker<R>,
) -> Body {
    let ready = linker.global(Value::Int);
    let result = linker.global(kind);
    let throwable = linker.classes.load_builtin(Builtin::Throwable);
    let failure = linker.global(Value::Ref(throwable));
    let error = linker.classes.load_builtin(Builtin::Error);
    let linkage = linker.classes.load_builtin(Builtin::LinkageError);
    let bootstrap = linker.exception(Builtin::BootstrapMethodError);
    let invocation = site.descriptor.starts_with('(');
    let release = linker.classes.target_release();
    let legacy = invocation && release == 8;
    let message = super::concat::word(
        if legacy {
            "call site initialization exception"
        } else {
            "bootstrap method initialization exception"
        },
        linker,
    );
    let copy_failure = linker.copy_constant_failure();
    // HotSpot records only the error type and detail for invokedynamic.
    // Dynamic constants also retain the direct cause on newer releases.
    let replay_cause = i32::from(!invocation && release >= 17);
    let fallback = if invocation {
        W::RefNull(NULL_REF)
    } else {
        W::Call(super::concat::word(&site.name, linker))
    };
    let cached = [
        W::GlobalGet(ready),
        W::If(BlockType::Empty),
        W::GlobalGet(failure),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::GlobalGet(result),
        W::Return,
        W::End,
        W::GlobalGet(failure),
        W::I32Const(replay_cause),
        W::RefNull(NULL_REF),
        W::Call(copy_failure),
        W::Throw(TAG),
        W::End,
    ];

    let mut code = cached.to_vec();
    exceptions::open_catch(&mut code);
    code.extend(resolution.code);
    code.push(W::LocalSet(RESULT));
    // A guest thread may have published the result while this bootstrap was running.
    code.extend(cached.iter().cloned());
    code.extend([
        W::LocalGet(RESULT),
        W::GlobalSet(result),
        W::I32Const(1),
        W::GlobalSet(ready),
        W::LocalGet(RESULT),
        W::Return,
    ]);
    exceptions::close_catch(&mut code);
    code.push(W::LocalSet(TEMPORARY));
    code.extend(cached);
    code.extend([
        W::LocalGet(TEMPORARY),
        W::RefTestNonNull(HeapType::Concrete(if legacy { bootstrap } else { error })),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(TEMPORARY),
        W::Else,
    ]);
    code.extend(exceptions::new_throwable(
        bootstrap,
        W::LocalGet(TEMPORARY),
        W::Call(message),
        true,
    ));
    code.extend([W::End, W::LocalSet(TEMPORARY)]);
    // Java 8 retries a failed invokedynamic bootstrap at the next execution.
    if release >= 11 {
        code.extend([
            W::LocalGet(TEMPORARY),
            W::RefTestNonNull(HeapType::Concrete(linkage)),
            W::If(BlockType::Empty),
            W::LocalGet(TEMPORARY),
            W::I32Const(replay_cause),
            fallback,
            W::Call(copy_failure),
            W::GlobalSet(failure),
            W::I32Const(1),
            W::GlobalSet(ready),
            W::End,
        ]);
    }
    code.extend([W::LocalGet(TEMPORARY), W::Throw(TAG), W::End]);
    Body::new(
        [PAYLOAD, kind.wasm()].into_iter().chain(resolution.locals),
        code,
    )
}

// HotSpot resolves a recorded exception by name through the bootstrap
// loader. An application-defined exception is not visible to that loader.
pub(super) fn missing_failure<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Vec<W<'static>>> {
    let mut code = vec![
        W::LocalGet(0),
        W::Call(linker.object_class_function()),
        W::Call(documents::virtual_call(
            Builtin::Class,
            "getName",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::I32Const('.' as i32),
        W::I32Const('/' as i32),
        W::Call(documents::virtual_call(
            Builtin::String,
            "replace",
            "(CC)Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(4),
    ];
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::NoClassDefFoundError),
        W::RefNull(NULL_REF),
        W::LocalGet(4),
        true,
    ));
    Ok(code)
}

/// HotSpot replays cached linkage failures from their types and messages.
pub(super) fn copy_failure<R>(
    classes: &Classes<R>,
    throwable: u32,
    string: u32,
    copy: u32,
    missing: &[W<'static>],
) -> (Signature, Body) {
    const SOURCE: u32 = 0;
    const INCLUDE_CAUSE: u32 = 1;
    const FALLBACK: u32 = 2;
    const CAUSE: u32 = 3;
    const MESSAGE: u32 = 4;
    let mut code = vec![
        W::LocalGet(SOURCE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(INCLUDE_CAUSE),
        W::If(BlockType::Empty),
        W::LocalGet(SOURCE),
    ];
    code.extend(exceptions::get_cause(throwable));
    code.extend([
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::Call(copy),
        W::LocalSet(CAUSE),
        W::End,
        W::LocalGet(SOURCE),
        W::RefCastNonNull(HeapType::Concrete(throwable)),
        W::StructGet {
            struct_type_index: throwable,
            field_index: exceptions::FLAGS_FIELD,
        },
        W::I32Const(exceptions::IMPLICIT_NPE),
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(SOURCE),
        W::RefCastNonNull(HeapType::Concrete(throwable)),
        W::StructGet {
            struct_type_index: throwable,
            field_index: exceptions::DETAIL_FIELD,
        },
        W::End,
        W::LocalTee(MESSAGE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(FALLBACK),
        W::LocalSet(MESSAGE),
        W::End,
    ]);
    for class in (0..classes.count())
        .rev()
        .filter(|&class| classes.is_subclass(class, throwable))
    {
        code.extend([
            W::LocalGet(SOURCE),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::If(BlockType::Empty),
        ]);
        if classes.builtin(class).is_none() {
            code.extend_from_slice(missing);
        } else if classes.field_types(class).count() == exceptions::THROWABLE_FIELDS.len() {
            code.extend(exceptions::new_throwable(
                class,
                W::LocalGet(CAUSE),
                W::LocalGet(MESSAGE),
                true,
            ));
        } else {
            code.push(W::LocalGet(SOURCE));
        }
        code.extend([W::Return, W::End]);
    }
    code.extend([W::LocalGet(SOURCE), W::End]);
    let signature = Signature {
        params: vec![Value::Ref(throwable), Value::Int, Value::Ref(string)],
        result: Some(Value::Ref(throwable)),
    };
    (signature, Body::new([PAYLOAD; 2], code))
}

// A direct ldc uses the same target and access checks as ConstantBootstraps.invoke.
// The method-handle dispatcher has already collected any trailing arguments.
pub(super) fn direct_handle<R: Read + Seek>(
    caller: u32,
    handle: &MethodHandle,
    linker: &mut Linker<R>,
) -> Result<(u32, u32, bool)> {
    use super::reflection::InvokeHelper;
    let call = MethodCall::resolve(caller, handle, linker)?;
    let ty = linker.handle_method_type(caller, &call.parameters, call.result)?;
    let varargs = call.collector.is_some();
    // Different symbolic owners can resolve to the same invokespecial target.
    // Resolve access and loader constraints first. Only the conversion body
    // is shared, never the handle object or its varargs wrapper.
    let special = match call.invocation {
        Invocation::Special(function) => Some((function, ty)),
        _ => None,
    };
    if let Some(key) = special
        && let Some(&adapter) = linker.special_adapters.get(&key)
    {
        return Ok((ty, adapter, varargs));
    }
    let result = call.result;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let mut resolution = Resolution::default();
    for (index, &kind) in call.parameters.iter().enumerate() {
        resolution.code.extend([
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(array)),
            W::I32Const(index as i32),
            W::ArrayGet(array),
            W::Call(linker.reflect_helper(InvokeHelper::HandleArgument(kind))),
        ]);
    }
    call.emit_target(linker, &mut resolution);
    match result {
        VOID => resolution.code.push(W::RefNull(NULL_REF)),
        Type::Primitive(p) => resolution.code.push(W::Call(linker.wrapper_factory(p))),
        Type::Reference(_) => {}
    }
    resolution.code.push(W::End);
    // Once all arguments are on the stack, local zero becomes TEMPORARY.
    // Reserve RESULT so saved arguments use the same layout as dynamic constants.
    let locals = std::iter::once(PAYLOAD).chain(resolution.locals);
    let adapter = linker.direct_handle_adapter(Body::new(locals, resolution.code));
    if let Some(key) = special {
        linker.special_adapters.insert(key, adapter);
    }
    Ok((ty, adapter, varargs))
}

pub(super) fn illegal_field_access(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<LinkageFailure>()
        .is_some_and(|failure| {
            matches!(
                failure.class,
                Builtin::IllegalAccessError | Builtin::IncompatibleClassChangeError
            )
        })
}

pub(super) fn throw_field_access<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.exception(Builtin::IllegalAccessError);
    let cause = linker.exception(Builtin::IllegalAccessException);
    code.extend(exceptions::new_throwable(
        class,
        W::StructNewDefault(cause),
        W::RefNull(NULL_REF),
        true,
    ));
    code.push(W::Throw(TAG));
}

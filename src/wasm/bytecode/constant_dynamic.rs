//! Resolution of dynamic constants in an archive's constant pool.

pub(super) mod api;
mod bootstrap;
pub(super) mod cast;
mod collector;
mod field;

use std::{
    collections::HashSet,
    io::{Read, Seek},
};

use anyhow::{Context, Result, ensure};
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
    cyclic: bool,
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
    let access = if let Value::Ref(class) = kind {
        linker.begin_module_descriptor(caller, index);
        let access = linker.check_class_access(caller, class);
        resolution
            .code
            .extend(linker.finish_module_operand().into_iter().map(W::Call));
        access
    } else {
        Ok(())
    };
    let result = access.and_then(|()| {
        let result = emit(caller, &file, &site, kind, linker, &mut resolution);
        if matches!(result, Ok(true)) {
            resolution.cyclic = references_self(&file, index, site.arguments)?;
        }
        result
    });
    finish(kind, signature, site, resolution, result, linker)
}

pub(super) fn bootstrap_site<R: Read + Seek>(
    caller: u32,
    index: u16,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body, bool)> {
    let file = linker
        .classes
        .file(caller)
        .context("missing invokedynamic caller")?;
    let site = file.dynamic_call(index)?;
    if super::concat::is_bootstrap(&site, linker.classes.target_release()) {
        let array = linker.classes.load("[Ljava/lang/String;")?;
        let kind = Value::Ref(array);
        let signature = Signature {
            params: vec![],
            result: Some(kind),
        };
        let mut resolution = Resolution::default();
        let result = concat_constants(caller, &file, &site, array, linker, &mut resolution);
        let (signature, body) = finish(kind, signature, site, resolution, result, linker)?;
        return Ok((signature, body, false));
    }
    let kind = Value::Ref(linker.classes.load_builtin(language::call_site::BASE));
    let signature = Signature {
        params: vec![],
        result: Some(kind),
    };
    let mut resolution = Resolution::default();
    // Resolve static arguments before reporting a malformed metafactory
    // call. Dynamic arguments must still use the actual bootstrap method.
    use super::lambda::{self, Bootstrap};
    let plan = if lambda::is_bootstrap(&site) {
        lambda::bootstrap(&file, &site, linker.classes.target_release())?
    } else {
        Bootstrap::Dynamic
    };
    let fails = matches!(plan, Bootstrap::WrongArity | Bootstrap::Invalid(..));
    let result = match plan {
        Bootstrap::WrongArity => reject_arity(caller, &file, &site, linker, &mut resolution),
        Bootstrap::Invalid(kind, message) => {
            stage_arguments(caller, &file, site.arguments, linker, &mut resolution).map(|_| {
                let class = linker.exception(kind);
                if let Some(message) = message {
                    exceptions::throw_new_with_message(
                        class,
                        W::Call(super::concat::word(&message, linker)),
                        &mut resolution.code,
                    );
                } else {
                    resolution.code.extend(exceptions::throw_new(class));
                }
                true
            })
        }
        Bootstrap::Dynamic => {
            bootstrap::emit(caller, &file, &site, linker, &mut resolution, true).map(|_| true)
        }
        Bootstrap::Direct => unreachable!("direct lambda has no bootstrap task"),
    };
    let always_throws = fails || result.is_err();
    let (signature, body) = finish(kind, signature, site, resolution, result, linker)?;
    Ok((signature, body, always_throws))
}

fn require_concat_value<R: Read + Seek>(
    local: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(super::concat::word(message, linker)),
        code,
    );
    code.push(W::End);
}

fn reject_arity<R: Read + Seek>(
    caller: u32,
    file: &ClassFile,
    site: &DynamicCall<'_>,
    linker: &mut Linker<R>,
    resolution: &mut Resolution,
) -> Result<bool> {
    stage_arguments(caller, file, site.arguments, linker, resolution)?;
    let count = site.arguments.len();
    let message = if site.bootstrap.name == "makeConcatWithConstants" {
        "cannot build collector".to_owned()
    } else {
        let mut args = vec!["Object"; 3 + count];
        if count <= 6 {
            args[..3].copy_from_slice(&["Lookup", "String", "MethodType"]);
        }
        let params = if super::lambda::is_bootstrap(site) {
            "Lookup,String,MethodType,MethodType,MethodHandle,MethodType"
        } else {
            "Lookup,String,MethodType"
        };
        format!(
            "cannot convert MethodHandle({params})CallSite to ({})Object",
            args.join(",")
        )
    };
    exceptions::throw_new_with_message(
        linker.exception(Builtin::WrongMethodTypeException),
        W::Call(super::concat::word(&message, linker)),
        &mut resolution.code,
    );
    Ok(true)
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
    if super::concat::wrong_arity(site) {
        return reject_arity(caller, file, site, linker, resolution);
    }
    let signature = linker.signature(&site.descriptor)?;
    let params = signature.params.len();
    let computed = super::concat::runtime_pattern(file, site, params)?;
    let staged = stage_arguments(
        caller,
        file,
        if computed {
            site.arguments
        } else {
            site.arguments.get(1..).unwrap_or_default()
        },
        linker,
        resolution,
    )?;
    let constants = if computed {
        let (local, ty) = staged[0];
        let string = linker.runtime_string();
        resolution.code.push(W::LocalGet(local));
        adapt_argument(ty, Type::Reference(string), linker, &mut resolution.code)?;
        resolution.code.push(W::LocalSet(TEMPORARY));
        require_concat_value(TEMPORARY, "Recipe is null", linker, &mut resolution.code);
        &staged[1..]
    } else {
        &staged[..]
    };
    let code = &mut resolution.code;
    for &(local, ty) in constants {
        if matches!(ty, Type::Reference(_)) {
            require_concat_value(local, "Cannot accept null constants", linker, code);
        }
    }
    let render_arrays =
        if computed && !constants.is_empty() && linker.classes.target_release() >= 17 {
            let objects = linker.classes.load("[Ljava/lang/Object;")?;
            for &(local, ty) in constants {
                code.push(W::LocalGet(local));
                adapt_argument(ty, Type::Reference(super::classes::OBJECT), linker, code)?;
            }
            code.push(W::ArrayNewFixed {
                array_type_index: objects,
                array_size: constants.len() as u32,
            });
            Some((objects, array))
        } else {
            None
        };
    if computed {
        let first = RESULT + 1 + resolution.locals.len() as u32;
        resolution.locals.extend(super::concat::pattern::validate(
            TEMPORARY,
            first,
            params,
            constants.len(),
            render_arrays,
            linker,
            code,
        )?);
        if render_arrays.is_none() {
            code.push(W::LocalGet(TEMPORARY));
        }
    }
    let error = super::concat::type_error(site, &signature, linker);
    // Java 11 checks the method type before rendering recipe constants.
    // Later releases render while parsing the recipe, before the check.
    if render_arrays.is_none()
        && !constants.is_empty()
        && (error.is_none() || linker.classes.target_release() >= 17)
    {
        let render = linker.object_to_string()?;
        for &(local, ty) in constants {
            code.push(W::LocalGet(local));
            adapt_argument(ty, Type::Reference(super::classes::OBJECT), linker, code)?;
            code.push(W::Call(render));
        }
    }
    if let Some(message) = error {
        exceptions::throw_new_with_message(
            linker.exception(Builtin::StringConcatException),
            W::Call(super::concat::word(&message, linker)),
            code,
        );
    } else if render_arrays.is_none() {
        code.push(W::ArrayNewFixed {
            array_type_index: array,
            array_size: staged.len() as u32,
        });
    }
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
    file: &ClassFile,
    site: &DynamicCall<'_>,
    kind: Value,
    linker: &mut Linker<R>,
    resolution: &mut Resolution,
) -> Result<bool> {
    let bootstrap = &site.bootstrap;
    if bootstrap.class != OWNER || site.handle_kind != 6 || site.interface {
        bootstrap::emit(caller, file, site, linker, resolution, false)?;
        return Ok(true);
    }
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
            if let Ok(name) = file.class_ref(*declaring) {
                static_final(caller, site, name, linker, code)?;
            } else {
                computed_static_final(caller, file, site, *declaring, linker, resolution)?;
            }
            Ok(true)
        }
        ("arrayVarHandle", VAR_ARRAY_BOOTSTRAP, [array]) => {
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
            field_variable(caller, file, site, [*owner, *field], linker, resolution)?;
            Ok(true)
        }
        ("invoke", INVOKE_BOOTSTRAP, [handle, arguments @ ..]) => {
            invoke(caller, file, site, *handle, arguments, linker, resolution)?;
            Ok(true)
        }
        ("explicitCast", CAST_BOOTSTRAP, [input]) if linker.classes.target_release() >= 15 => {
            let source = argument(caller, file, *input, linker, code)?;
            let target = Type::parse(&mut site.descriptor.as_str(), linker)?;
            match target {
                Type::Primitive(primitive) => cast::primitive(source, primitive, linker, code),
                Type::Reference(_) => adapt_argument(source, target, linker, code)?,
            }
            Ok(true)
        }
        _ => standard_linkage_failure(caller, file, site, linker, resolution),
    }
}

// A missing bootstrap method fails before the VM resolves its arguments.
// An existing method with the wrong arity fails during handle adaptation,
// after all static arguments have been resolved in constant pool order.
fn standard_linkage_failure<R: Read + Seek>(
    caller: u32,
    file: &ClassFile,
    site: &DynamicCall<'_>,
    linker: &mut Linker<R>,
    resolution: &mut Resolution,
) -> Result<bool> {
    let method = &site.bootstrap;
    let (params, result) = crate::wasm::dynamic_class::method_signature(&method.descriptor)
        .context("invalid dynamic constant bootstrap descriptor")?;
    let available = match (method.name.as_str(), method.descriptor.as_str()) {
        ("nullConstant" | "getStaticFinal", OBJECT_BOOTSTRAP)
        | ("primitiveClass", CLASS_BOOTSTRAP)
        | ("enumConstant", ENUM_BOOTSTRAP)
        | ("getStaticFinal", DECLARED_FIELD_BOOTSTRAP)
        | ("invoke", INVOKE_BOOTSTRAP)
        | ("arrayVarHandle", VAR_ARRAY_BOOTSTRAP)
        | ("fieldVarHandle" | "staticFieldVarHandle", VAR_FIELD_BOOTSTRAP) => true,
        ("explicitCast", CAST_BOOTSTRAP) => linker.classes.target_release() >= 15,
        _ => false,
    };
    if !available {
        let args = params
            .into_iter()
            .map(super::descriptor_type_name)
            .collect::<Vec<_>>()
            .join(", ");
        return Err(LinkageFailure::with_message(
            Builtin::NoSuchMethodError,
            format_args!(
                "'{} java.lang.invoke.ConstantBootstraps.{}({args})'",
                super::descriptor_type_name(result),
                method.name
            ),
        )
        .into());
    }
    stage_arguments(caller, file, site.arguments, linker, resolution)?;
    let message = if method.name == "invoke" {
        "cannot build collector".to_owned()
    } else {
        let simple = |descriptor: &str| {
            super::descriptor_type_name(descriptor)
                .rsplit(['.', '$'])
                .next()
                .unwrap()
                .to_owned()
        };
        let parameters = params.into_iter().map(simple).collect::<Vec<_>>().join(",");
        let mut target = vec!["Object"; 3 + site.arguments.len()];
        if site.arguments.len() <= 6 {
            target[..2].copy_from_slice(&["Lookup", "String"]);
            // The VM uses the erased metadata parameter when a bootstrap
            // argument itself needs dynamic resolution.
            if !site
                .arguments
                .iter()
                .any(|&arg| matches!(file.dynamic_constant(arg), Ok(Some(_))))
            {
                target[2] = "Class";
            }
        }
        format!(
            "cannot convert MethodHandle({parameters}){} to ({})Object",
            simple(result),
            target.join(",")
        )
    };
    exceptions::throw_new_with_message(
        linker.exception(Builtin::WrongMethodTypeException),
        W::Call(super::concat::word(&message, linker)),
        &mut resolution.code,
    );
    Ok(true)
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
    lookup_field(caller, site, [owner, field], hint, linker, code)
}

fn computed_static_final<R: Read + Seek>(
    caller: u32,
    file: &ClassFile,
    site: &DynamicCall<'_>,
    declaring: u16,
    linker: &mut Linker<R>,
    resolution: &mut Resolution,
) -> Result<()> {
    let class = Type::Reference(linker.classes.load_builtin(Builtin::Class));
    let source = argument(caller, file, declaring, linker, &mut resolution.code)?;
    adapt_argument(source, class, linker, &mut resolution.code)?;
    let owner = resolution.save(class);
    let expected = Type::parse(&mut site.descriptor.as_str(), linker)?;
    resolution.code.push(W::Call(expected.mirror(linker)));
    let field = resolution.save(class);
    let code = &mut resolution.code;
    lookup_field(caller, site, [owner, field], None, linker, code)?;
    code.push(W::LocalSet(TEMPORARY));
    language::method_handle::fields::read_final(
        TEMPORARY,
        W::Call(super::concat::word(&site.name, linker)),
        linker,
        code,
    )?;
    adapt_argument(
        Type::Reference(super::classes::OBJECT),
        expected,
        linker,
        code,
    )
}

// Keep access checks in the caller's Lookup. A failed lookup can reuse
// the field type local for its detail string even for primitive constants.
fn lookup_field<R: Read + Seek>(
    caller: u32,
    site: &DynamicCall<'_>,
    [owner, field]: [u32; 2],
    hint: Option<super::reflection::Hint>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (name, descriptor) = match site.bootstrap.name.as_str() {
        "getStaticFinal" => ("findStaticGetter", language::method_handle::fields::FIND),
        "fieldVarHandle" => ("findVarHandle", language::var_handle::fields::FIND),
        "staticFieldVarHandle" => ("findStaticVarHandle", language::var_handle::fields::FIND),
        _ => unreachable!(),
    };
    let target = MethodRef {
        class: language::lookup::BUILTIN.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    let literal = super::concat::word(&site.name, linker);
    let field_name = Some(super::reflection::Hint::StringLiteral(literal));
    let (find, _) =
        linker.virtual_call_with_hints(caller, &target, false, None, [hint, field_name, None])?;
    code.push(W::Block(BlockType::Result(PAYLOAD)));
    exceptions::open_catch(code);
    language::lookup::original(caller, linker, code);
    code.extend([
        W::LocalGet(owner),
        W::Call(literal),
        W::LocalGet(field),
        W::Call(find),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    lookup_failure(owner, field, W::Call(literal), linker, code)
}

fn lookup_failure<R: Read + Seek>(
    owner: u32,
    field: u32,
    field_name: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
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
            W::Call(super::concat::word(" ", linker)),
            field_name,
            W::Call(super::concat::word("'", linker)),
            W::Call(linker.concatenate_strings(7)),
        ]);
    } else {
        code.push(field_name);
    }
    code.push(W::LocalSet(field));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NoSuchFieldError),
        W::LocalGet(field),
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
        W::LocalSet(field),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalAccessError),
        W::LocalGet(TEMPORARY),
        W::LocalGet(field),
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

// Only a constant on a cycle needs a runtime reentry check. Walking
// iteratively also handles shared subgraphs without recursive compilation.
fn references_self(file: &ClassFile, root: u16, arguments: &[u16]) -> Result<bool> {
    let mut pending = arguments.to_vec();
    let mut visited = HashSet::new();
    while let Some(index) = pending.pop() {
        if index == root {
            return Ok(true);
        }
        if visited.insert(index)
            && let Some(site) = file.dynamic_constant(index)?
        {
            pending.extend_from_slice(site.arguments);
        }
    }
    Ok(false)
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
    if !file.is_method_handle_constant(handle)? {
        return invoke_computed(caller, file, site, linker, resolution);
    }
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

// A nested CONSTANT_Dynamic may produce an arbitrary adapted or bound
// handle. Its type and collector status become known only at resolution.
fn invoke_computed<R: Read + Seek>(
    caller: u32,
    file: &ClassFile,
    site: &DynamicCall<'_>,
    linker: &mut Linker<R>,
    resolution: &mut Resolution,
) -> Result<()> {
    use documents::virtual_call;
    use language::method_handle::HANDLE;
    use language::method_type::BUILTIN as METHOD_TYPE;
    // Resolve all bootstrap arguments in order before adapting any of them.
    let loaded = stage_arguments(caller, file, site.arguments, linker, resolution)?;
    let (handle, source) = loaded[0];
    let expected = Type::parse(&mut site.descriptor.as_str(), linker)?;
    let code = &mut resolution.code;
    code.push(W::LocalGet(handle));
    adapt_argument(
        source,
        Type::Reference(linker.classes.load_builtin(HANDLE)),
        linker,
        code,
    )?;
    code.push(W::LocalSet(TEMPORARY));
    documents::nonnull(TEMPORARY, linker, code);
    let method_type = virtual_call(HANDLE, "type", "()Ljava/lang/invoke/MethodType;", linker)?;
    let mirror = expected.mirror(linker);
    code.extend([
        W::LocalGet(TEMPORARY),
        W::Call(method_type),
        W::Call(virtual_call(
            METHOD_TYPE,
            "returnType",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(mirror),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEMPORARY),
        W::LocalGet(TEMPORARY),
        W::Call(method_type),
        W::Call(mirror),
        W::Call(virtual_call(
            METHOD_TYPE,
            "changeReturnType",
            "(Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::Call(virtual_call(
            HANDLE,
            "asType",
            "(Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;",
            linker,
        )?),
        W::LocalGet(TEMPORARY),
        W::Call(virtual_call(HANDLE, "isVarargsCollector", "()Z", linker)?),
        W::Call(virtual_call(
            HANDLE,
            "withVarargs",
            "(Z)Ljava/lang/invoke/MethodHandle;",
            linker,
        )?),
        W::LocalSet(TEMPORARY),
        W::End,
        W::LocalGet(TEMPORARY),
    ]);
    let object = Type::Reference(super::classes::OBJECT);
    for &(local, ty) in &loaded[1..] {
        code.push(W::LocalGet(local));
        adapt_argument(ty, object, linker, code)?;
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: linker.classes.load("[Ljava/lang/Object;")?,
            array_size: (loaded.len() - 1) as u32,
        },
        W::Call(virtual_call(
            HANDLE,
            "invokeWithArguments",
            "([Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?),
    ]);
    adapt_argument(object, expected, linker, code)
}

enum RequestedType {
    Result(Type),
    Arguments(Vec<&'static str>),
}

struct MethodCall {
    // The selected declaration can differ from the symbolic owner for
    // inherited members and for invokespecial selection.
    declaring_class: u32,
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
        let (invocation, receiver, varargs, declaring_class) =
            resolve_invocation(caller, handle, linker)?;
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
            declaring_class,
            invocation,
            parameters,
            result,
            collector,
        })
    }

    fn fixed_count(&self) -> usize {
        self.parameters.len() - usize::from(self.collector.is_some())
    }

    fn display_type<R: Read + Seek>(&self, result: Type, linker: &Linker<R>) -> String {
        let name = |ty: Type| match ty {
            Type::Primitive(p) => p.name().to_owned(),
            Type::Reference(id) => linker.classes.simple_name(id),
        };
        let params = self
            .parameters
            .iter()
            .copied()
            .map(name)
            .collect::<Vec<_>>()
            .join(",");
        format!("({params}){}", name(result))
    }

    fn wrong_type<R: Read + Seek>(
        &self,
        target: RequestedType,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        let message = if matches!(target, RequestedType::Arguments(_)) && self.collector.is_some() {
            "cannot build collector".to_owned()
        } else {
            let source = self.display_type(self.result, linker);
            let requested = match target {
                RequestedType::Result(to) => self.display_type(to, linker),
                RequestedType::Arguments(args) => format!("({})Object", args.join(",")),
            };
            format!("cannot convert MethodHandle{source} to {requested}")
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
) -> Result<(Invocation, Option<Type>, bool, u32)> {
    let target = &handle.target;
    if handle.kind == 7 {
        let (function, varargs, declaring_class) =
            linker.constant_special_handle(caller, target, handle.interface)?;
        return Ok((
            Invocation::Special(function),
            Some(Type::Reference(caller)),
            varargs,
            declaring_class,
        ));
    }
    let (class, varargs, declaring_class) =
        linker.constant_handle_owner(caller, target, handle.interface)?;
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
    Ok((invocation, receiver, varargs, declaring_class))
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
        let class = linker.emit_method_type_literal(caller, index, &descriptor, code)?;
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
            linker.begin_module_reference(caller, index);
            let target = linker.cast_target(caller, &name);
            code.extend(linker.finish_module_operand().into_iter().map(W::Call));
            let target = target?;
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

pub(super) fn zero(kind: Value) -> W<'static> {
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
    // Reentry happens only after earlier arguments have run. A Java error
    // can be caught by the application, unlike a native Wasm stack trap.
    // Restore the previous owner on either exit for nested guest threads.
    let mut locals = resolution.locals;
    let mut restore = Vec::new();
    if resolution.cyclic {
        let thread = linker.classes.load_builtin(Builtin::Thread);
        let owner = linker.global(Value::Ref(thread));
        let previous = RESULT + 1 + locals.len() as u32;
        locals.push(PAYLOAD);
        let current = linker.current_thread();
        code.extend([
            W::GlobalGet(owner),
            W::LocalTee(previous),
            W::Call(current),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::StackOverflowError),
        ));
        code.extend([W::End, W::Call(current), W::GlobalSet(owner)]);
        restore.extend([W::LocalGet(previous), W::GlobalSet(owner)]);
    }
    exceptions::open_catch(&mut code);
    code.extend(resolution.code);
    code.push(W::LocalSet(RESULT));
    code.extend(restore.iter().cloned());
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
    code.extend(restore);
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
    Body::new([PAYLOAD, kind.wasm()].into_iter().chain(locals), code)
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
    let adapter = emit_handle_adapter(call, handle, linker)?;
    if let Some(key) = special {
        linker.special_adapters.insert(key, adapter);
    }
    Ok((ty, adapter, varargs))
}

// The caller-specific MethodType of findSpecial is created at runtime.
// Only compile the declaration's unboxed entry point here.
pub(super) fn special_entry<R: Read + Seek>(
    owner: u32,
    handle: &MethodHandle,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let call = MethodCall::resolve(owner, handle, linker)?;
    emit_handle_adapter(call, handle, linker)
}

fn emit_handle_adapter<R: Read + Seek>(
    call: MethodCall,
    handle: &MethodHandle,
    linker: &mut Linker<R>,
) -> Result<u32> {
    use super::reflection::InvokeHelper;
    let result = call.result;
    let declaring_class = call.declaring_class;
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
    let adapter =
        linker.direct_handle_adapter(declaring_class, handle, Body::new(locals, resolution.code));
    Ok(adapter)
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

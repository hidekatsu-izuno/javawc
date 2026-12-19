//! Finds the origin of Java reflection objects sent between Wasm instances.

use std::{collections::HashMap, mem};

use javawc::wasm::archive_runtime::{
    Import, MODULE,
    method_metadata::{INVOCATION_DETAILS, LEGACY_QUERIES, Query},
};
use wasmtime::{
    AnyRef, ArrayRef, Caller, EqRef, Func, I31, Linker, Result, RootScope, Rooted, StructRef,
    TypedFunc, Val, WeakGcRef, error::Context,
};

use super::{
    Runtime, call_classified, hierarchy::SyntheticMethod, key, object_classifier, record_transfer,
    with_classes,
};

struct Entry {
    method: WeakGcRef,
    target: Target,
}

use crate::runtime_cli::archive::GuestRef as Reference;

#[derive(Clone)]
enum Target {
    Proxy(SyntheticMethod),
    Linked {
        origin: WeakGcRef,
        metadata: Metadata,
        adapter: Option<LinkedAdapter>,
    },
}

#[derive(Clone)]
enum LinkedAdapter {
    Executable(SyntheticMethod),
    Field {
        function: Func,
        classifier: Option<Func>,
    },
}

#[derive(Clone)]
enum Metadata {
    InvocationDetails(TypedFunc<Reference, Reference>),
    Queries {
        read: TypedFunc<(Reference, i32, Reference), Reference>,
        supported: u64,
    },
}

impl Metadata {
    fn invocation_details<T>(
        &self,
        caller: &mut Caller<'_, T>,
        method: Rooted<StructRef>,
    ) -> Result<Reference> {
        let method = Some(method.to_eqref());
        match self {
            Self::InvocationDetails(read) => read.call(caller, method),
            Self::Queries { read, .. } => read.call(caller, (method, INVOCATION_DETAILS, None)),
        }
    }
}

fn register_linked<T>(
    caller: &mut Caller<'_, T>,
    runtime: Runtime<T>,
    receiver: Rooted<StructRef>,
    origin: Rooted<StructRef>,
    metadata: Metadata,
    adapter: Option<LinkedAdapter>,
) -> Result<()> {
    let target = Target::Linked {
        origin: WeakGcRef::new(&mut *caller, origin.to_anyref())?,
        metadata,
        adapter,
    };
    with_classes(caller, runtime, |classes, caller| {
        classes
            .reflective_methods
            .register(caller, receiver, target)
    })
}

#[derive(Default)]
pub(super) struct Methods(HashMap<u64, Vec<Entry>>);

impl Methods {
    pub(super) fn refresh<T>(&mut self, caller: &mut Caller<'_, T>) -> Result<()> {
        for entry in mem::take(&mut self.0).into_values().flatten() {
            let mut scope = RootScope::new(&mut *caller);
            if let Some(method) = entry.method.upgrade(&mut scope)? {
                self.0.entry(key(&scope, &method)?).or_default().push(entry);
            }
        }
        Ok(())
    }

    fn register<T>(
        &mut self,
        caller: &mut Caller<'_, T>,
        method: Rooted<StructRef>,
        target: Target,
    ) -> Result<()> {
        let method = method.to_anyref();
        let hash = key(&*caller, &method)?;
        let method = WeakGcRef::new(caller, method)?;
        self.0
            .entry(hash)
            .or_default()
            .push(Entry { method, target });
        Ok(())
    }

    fn target<T>(
        &self,
        caller: &mut Caller<'_, T>,
        method: Rooted<StructRef>,
    ) -> Result<Option<Target>> {
        let method = method.to_anyref();
        let hash = key(&*caller, &method)?;
        for entry in self.0.get(&hash).into_iter().flatten() {
            if let Some(candidate) = entry.method.upgrade(&mut *caller)?
                && Rooted::ref_eq(&*caller, &candidate, &method)?
            {
                return Ok(Some(entry.target.clone()));
            }
        }
        Ok(None)
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>, runtime: Runtime<T>) -> Result<()> {
    for import in [
        Import::RegisterLinkedMethod,
        Import::RegisterLinkedMethodMetadata,
    ] {
        linker.func_wrap(
            MODULE,
            import.name(),
            move |mut caller: Caller<'_, T>,
                  method: Rooted<StructRef>,
                  origin: Rooted<StructRef>,
                  callback: Option<Func>| {
                let callback = callback.context("missing linked method metadata callback")?;
                let metadata = if import == Import::RegisterLinkedMethod {
                    Metadata::InvocationDetails(callback.typed(&caller)?)
                } else {
                    Metadata::Queries {
                        read: callback.typed(&caller)?,
                        supported: LEGACY_QUERIES,
                    }
                };
                register_linked(&mut caller, runtime, method, origin, metadata, None)
            },
        )?;
    }
    linker.func_wrap(
        MODULE,
        Import::RegisterReflectionMetadata.name(),
        move |mut caller: Caller<'_, T>,
              receiver: Rooted<StructRef>,
              origin: Rooted<StructRef>,
              supported: i64,
              callback: Option<Func>| {
            let metadata = Metadata::Queries {
                read: callback
                    .context("missing reflection metadata callback")?
                    .typed(&caller)?,
                supported: supported as u64,
            };
            register_linked(&mut caller, runtime, receiver, origin, metadata, None)?;
            Ok(receiver)
        },
    )?;
    for import in [Import::RegisterProxyExecutable, Import::RegisterLinkedField] {
        linker.func_wrap(
            MODULE,
            import.name(),
            move |mut caller: Caller<'_, T>,
                  receiver: Rooted<StructRef>,
                  origin: Rooted<StructRef>,
                  supported: i64,
                  callback: Option<Func>,
                  adapter: Option<Func>| {
                let metadata = Metadata::Queries {
                    read: callback
                        .context("missing linked member metadata callback")?
                        .typed(&caller)?,
                    supported: supported as u64,
                };
                let function = adapter.context("missing linked member adapter")?;
                let classifier = object_classifier(&mut caller);
                let adapter = if import == Import::RegisterLinkedField {
                    LinkedAdapter::Field {
                        function,
                        classifier,
                    }
                } else {
                    LinkedAdapter::Executable(SyntheticMethod {
                        function,
                        classifier: classifier.context("missing proxy classifier")?,
                    })
                };
                register_linked(
                    &mut caller,
                    runtime,
                    receiver,
                    origin,
                    metadata,
                    Some(adapter),
                )?;
                Ok(receiver)
            },
        )?;
    }
    for (import, member) in [
        (Import::ResolveLinkedMethod, "method"),
        (Import::ResolveMethodInvocation, "method"),
        (Import::ResolveConstructorInvocation, "constructor"),
        (Import::ResolveLinkedField, "field"),
        (Import::ResolveFieldStorage, "field"),
    ] {
        linker.func_wrap(
            MODULE,
            import.name(),
            move |mut caller: Caller<'_, T>,
                  method: Rooted<StructRef>,
                  origin: Rooted<StructRef>|
                  -> Result<Reference> {
                let Some(Target::Linked {
                    origin: source,
                    metadata,
                    adapter,
                }) = with_classes(&mut caller, runtime, |classes, caller| {
                    classes.reflective_methods.target(caller, method)
                })?
                else {
                    return Ok(None);
                };
                let source = source
                    .upgrade(&mut caller)?
                    .with_context(|| format!("unloaded reflection {member} origin"))?;
                if Rooted::ref_eq(&caller, &source, &origin.to_anyref())? {
                    return Ok(None);
                }
                let details = |caller: &mut Caller<'_, T>| {
                    metadata
                        .invocation_details(caller, method)?
                        .with_context(|| format!("missing linked {member} metadata"))?
                        .as_array(caller)?
                        .with_context(|| format!("invalid linked {member} metadata"))
                };
                let resolved = if matches!(
                    import,
                    Import::ResolveLinkedMethod
                        | Import::ResolveMethodInvocation
                        | Import::ResolveConstructorInvocation
                ) {
                    let details = if import == Import::ResolveConstructorInvocation {
                        // Constructors have an implicit JVM name and void result.
                        // Use ordinary queries so older origin images work too.
                        let mut read = |query| {
                            let value =
                                read_query(&mut caller, runtime, method, None, query, None)?
                                    .and_then(|(_, value)| value)
                                    .context("missing linked constructor metadata")?;
                            Ok::<_, wasmtime::Error>(Val::AnyRef(Some(value.to_anyref())))
                        };
                        [
                            Val::AnyRef(None),
                            read(Query::ParameterTypes)?,
                            Val::AnyRef(None),
                            read(Query::Owner)?,
                        ]
                    } else {
                        details(&mut caller)?
                            .elems(&mut caller)?
                            .collect::<Vec<_>>()
                            .try_into()
                            .ok()
                            .context("invalid linked method details")?
                    };
                    super::super::dynamic_classes::resolve_linked_method(
                        &mut caller,
                        runtime,
                        method,
                        details,
                        |caller| {
                            if import == Import::ResolveLinkedMethod {
                                return Ok(None);
                            }
                            Ok(
                                read_query(caller, runtime, method, None, Query::Modifiers, None)?
                                    .map(|(modifiers, _)| modifiers),
                            )
                        },
                    )?
                } else {
                    let details = details(&mut caller)?;
                    super::super::dynamic_classes::resolve_linked_field(
                        &mut caller,
                        runtime,
                        method,
                        details,
                        import == Import::ResolveFieldStorage
                            && matches!(adapter, Some(LinkedAdapter::Field { .. })),
                    )?
                };
                // A foreign table index must never be used as a local index.
                let resolved = resolved.map_or_else(
                    || AnyRef::from_i31(&mut caller, I31::wrapping_u32(0)),
                    |method| method.to_anyref(),
                );
                resolved.as_eqref(&mut caller)
            },
        )?;
    }
    linker.func_wrap(
        MODULE,
        Import::ReadLinkedMethodMetadata.name(),
        move |mut caller: Caller<'_, T>,
              method: Rooted<StructRef>,
              origin: Rooted<StructRef>,
              query: i32,
              operand: Reference| {
            let query = Query::from_id(query).context("invalid linked method metadata query")?;
            Ok(
                read_query(&mut caller, runtime, method, Some(origin), query, operand)?
                    .map_or((0, 0, None), |(number, reference)| (1, number, reference)),
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::AccessLinkedBuiltinField.name(),
        move |mut caller: Caller<'_, T>,
              field: Rooted<StructRef>,
              receiver: Reference,
              operation: i32,
              value: Reference| {
            let Some(Target::Linked {
                adapter:
                    Some(LinkedAdapter::Field {
                        function,
                        classifier,
                    }),
                ..
            }) = with_classes(&mut caller, runtime, |classes, caller| {
                classes.reflective_methods.target(caller, field)
            })?
            else {
                return Err(wasmtime::format_err!(
                    "missing linked field storage adapter"
                ));
            };
            let mut result = [Val::AnyRef(None)];
            call_classified(
                &mut caller,
                runtime,
                classifier,
                function,
                &[
                    Val::AnyRef(Some(field.to_anyref())),
                    Val::AnyRef(receiver.map(|receiver| receiver.to_anyref())),
                    Val::I32(operation),
                    Val::AnyRef(value.map(|value| value.to_anyref())),
                ],
                &mut result,
            )?;
            match result[0].anyref().flatten() {
                Some(value) => value.as_eqref(&mut caller),
                None => Ok(None),
            }
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::RegisterProxyMethod.name(),
        move |mut caller: Caller<'_, T>, method: Rooted<StructRef>, adapter: Option<Func>| {
            let adapter = SyntheticMethod {
                function: adapter.context("missing proxy reflection adapter")?,
                classifier: object_classifier(&mut caller).context("missing proxy classifier")?,
            };
            with_classes(&mut caller, runtime, |classes, caller| {
                classes
                    .reflective_methods
                    .register(caller, method, Target::Proxy(adapter))
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CallProxyMethod.name(),
        move |mut caller: Caller<'_, T>,
              method: Rooted<StructRef>,
              receiver: Option<Rooted<EqRef>>,
              arguments: Option<Rooted<ArrayRef>>,
              source: Rooted<StructRef>,
              check: Option<Func>|
              -> Result<(i32, Option<Rooted<EqRef>>)> {
            let adapter = match with_classes(&mut caller, runtime, |classes, caller| {
                classes.reflective_methods.target(caller, method)
            })? {
                Some(
                    Target::Proxy(adapter)
                    | Target::Linked {
                        adapter: Some(LinkedAdapter::Executable(adapter)),
                        ..
                    },
                ) => adapter,
                _ => return Ok((0, None)),
            };
            let receiver = Val::AnyRef(receiver.map(|receiver| receiver.to_anyref()));
            let check = check.context("missing proxy reflection access check")?;
            check.call(
                &mut caller,
                &[
                    Val::AnyRef(Some(method.to_anyref())),
                    Val::AnyRef(Some(source.to_anyref())),
                    receiver,
                ],
                &mut [],
            )?;
            if let Some(classify) = object_classifier(&mut caller) {
                record_transfer(&mut caller, runtime, classify, &receiver)?;
                if let Some(arguments) = arguments {
                    let elements: Vec<_> = arguments.elems(&mut caller)?.collect();
                    for value in elements {
                        record_transfer(&mut caller, runtime, classify, &value)?;
                    }
                }
            }
            let mut result = [Val::AnyRef(None)];
            call_classified(
                &mut caller,
                runtime,
                Some(adapter.classifier),
                adapter.function,
                &[
                    receiver,
                    Val::AnyRef(arguments.map(|arguments| arguments.to_anyref())),
                ],
                &mut result,
            )?;
            let value = result[0]
                .anyref()
                .flatten()
                .map(|value| value.as_eqref(&mut caller))
                .transpose()?
                .flatten();
            Ok((1, value))
        },
    )?;
    Ok(())
}

fn read_query<T>(
    caller: &mut Caller<'_, T>,
    runtime: Runtime<T>,
    method: Rooted<StructRef>,
    origin: Option<Rooted<StructRef>>,
    query: Query,
    operand: Reference,
) -> Result<Option<(i32, Reference)>> {
    let Some(Target::Linked {
        origin: source,
        metadata: Metadata::Queries { read, supported },
        ..
    }) = with_classes(caller, runtime, |classes, caller| {
        classes.reflective_methods.target(caller, method)
    })?
    else {
        return Ok(None);
    };
    if supported & query.bit() == 0 {
        return Ok(None);
    }
    if let Some(origin) = origin {
        let source = source
            .upgrade(&mut *caller)?
            .context("unloaded method origin")?;
        if Rooted::ref_eq(&*caller, &source, &origin.to_anyref())? {
            return Ok(None);
        }
    }
    let value = read.call(
        &mut *caller,
        (Some(method.to_eqref()), query as i32, operand),
    )?;
    if query.scalar() {
        let carrier = value
            .context("missing method metadata number")?
            .as_array(&mut *caller)?
            .context("invalid method metadata number")?;
        Ok(Some((carrier.get(&mut *caller, 0)?.unwrap_i32(), None)))
    } else {
        Ok(Some((0, value)))
    }
}

pub(in crate::runtime_cli::archive) fn dispatch_metadata<T>(
    caller: &mut Caller<'_, T>,
    runtime: Runtime<T>,
    object: Rooted<AnyRef>,
    query: Query,
    args: &[Val],
    results: &mut [Val],
) -> Result<bool> {
    let method = object
        .as_struct(&*caller)?
        .context("invalid linked method receiver")?;
    let operand = if query.has_operand() {
        args[1]
            .anyref()
            .flatten()
            .map(|value| value.as_eqref(&mut *caller))
            .transpose()?
            .flatten()
    } else {
        None
    };
    let Some((number, reference)) = read_query(caller, runtime, method, None, query, operand)?
    else {
        return Ok(false);
    };
    results[0] = if query.scalar() {
        Val::I32(number)
    } else {
        Val::AnyRef(reference.map(|value| value.to_anyref()))
    };
    Ok(true)
}

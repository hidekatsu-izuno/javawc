//! Select reflective methods across a hierarchy that can span Wasm modules.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use std::collections::HashSet;

use indexmap::IndexMap;
use unjw::wasm::{archive_runtime::MODULE, dynamic_class};
use wasmtime::{Caller, Func, Linker, TypedFunc, Val, error::Context};

use super::{GuestArray, Import, Object, Payload, Result, array, units};

pub(super) use crate::runtime_cli::archive::GuestRef as Reference;
pub(super) type ReadReference = TypedFunc<Reference, Reference>;
type Subtype = TypedFunc<(Reference, Reference), i32>;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::QueryDefinedMethods.name(),
        |mut caller: Caller<'_, T>,
         owner: Object,
         name: Option<GuestArray>,
         parameters: Option<GuestArray>,
         flags: i32,
         template: GuestArray,
         declared: Option<Func>,
         superclass: Option<Func>,
         interfaces: Option<Func>,
         metadata: Option<Func>,
         subtype: Option<Func>| {
            // Single-method searches need no result array. A special lookup
            // passes the requested return class in that otherwise unused slot.
            let special_result = if flags & dynamic_class::SPECIAL_LOOKUP != 0 {
                let value = template.get(&mut caller, 0)?;
                let result =
                    structure(&mut caller, value)?.context("missing special method result type")?;
                Some(type_key(&mut caller, result)?)
            } else {
                None
            };
            let declared = declared.context("missing declared methods callback")?;
            let callbacks = Callbacks {
                special_result,
                java8_lookup: flags & dynamic_class::JAVA8_PUBLIC_LOOKUP != 0,
                declared: if flags & dynamic_class::FILTER_DECLARATIONS != 0 {
                    Declarations::Matching(declared.typed(&caller)?, template)
                } else {
                    Declarations::All(declared.typed(&caller)?)
                },
                superclass: superclass
                    .context("missing superclass callback")?
                    .typed(&caller)?,
                interfaces: interfaces
                    .context("missing interfaces callback")?
                    .typed(&caller)?,
                metadata: metadata
                    .context("missing method metadata callback")?
                    .typed(&caller)?,
                subtype: subtype
                    .context("missing assignability callback")?
                    .typed(&caller)?,
            };
            let key = match name {
                Some(name) => {
                    let Some(parameters) = type_keys(&mut caller, parameters)? else {
                        return Ok((None, None));
                    };
                    Some(MethodKey {
                        name: units(&mut caller, &name)?,
                        parameters,
                    })
                }
                None => None,
            };
            let methods = callbacks.collect(&mut caller, owner, flags & 1 != 0, key.as_ref())?;
            if let Some(key) = key {
                let candidates = methods.get(&key).map_or(&[][..], Vec::as_slice);
                // merge already removed overridden declarations. For an exact
                // descriptor, a single concrete default wins over abstract
                // peers. Multiple defaults resolve to a throwing JVM stub.
                if special_result.is_some() && candidates.len() > 1 {
                    let mut defaults = candidates.iter().filter(|m| m.concrete_default);
                    if let Some(first) = defaults.next() {
                        if defaults.next().is_some() {
                            // Signal the conflict through the unused enumeration
                            // result and retain the reflective declaration.
                            return Ok((Some(template), Some(candidates[0].object)));
                        }
                        return Ok((None, Some(first.object)));
                    }
                }
                let candidate = callbacks.most_specific(&mut caller, candidates)?;
                return Ok((None, candidate));
            }
            let values: Vec<_> = methods
                .into_values()
                .flatten()
                .map(|method| Val::AnyRef(Some(method.object.to_anyref().into())))
                .collect();
            Ok((Some(array(&mut caller, &template, &values)?), None))
        },
    )?;
    Ok(())
}

enum Declarations {
    All(ReadReference),
    Matching(TypedFunc<(Reference, Reference), Reference>, GuestArray),
}

struct Callbacks {
    special_result: Option<TypeKey>,
    java8_lookup: bool,
    declared: Declarations,
    superclass: ReadReference,
    interfaces: ReadReference,
    metadata: ReadReference,
    subtype: Subtype,
}

#[derive(Debug, PartialEq, Eq, Hash)]
struct MethodKey {
    name: Vec<u16>,
    parameters: Vec<TypeKey>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct TypeKey {
    element: i32,
    rank: u16,
}

struct Method {
    object: Object,
    owner: Object,
    interface: bool,
    concrete_default: bool,
    result: Object,
    result_key: TypeKey,
}

impl Callbacks {
    fn collect<T>(
        &self,
        caller: &mut Caller<'_, T>,
        owner: Object,
        public: bool,
        search: Option<&MethodKey>,
    ) -> Result<IndexMap<MethodKey, Vec<Method>>> {
        let mut pending = vec![(owner, true, 0)];
        let mut visited = HashSet::new();
        let mut methods = IndexMap::<_, Vec<Method>>::new();
        let mut floor = 0;
        while pending.len() > floor {
            let (owner, include_static, interface_base) = pending.pop().unwrap();
            let id = owner
                .payload_field(&mut *caller, dynamic_class::MIRROR_ID as usize)?
                .unwrap_i32();
            if !visited.insert((id, include_static)) {
                continue;
            }
            let owner_ref = Some(owner.to_eqref());
            let flags = owner
                .payload_field(&mut *caller, dynamic_class::MIRROR_FLAGS as usize)?
                .unwrap_i32();
            let interface = flags & i32::from(dynamic_class::INTERFACE_ACCESS) != 0;
            let declarations = match &self.declared {
                Declarations::All(read) => read_array(caller, read, owner_ref)?,
                Declarations::Matching(read, descriptor) => read
                    .call(&mut *caller, (owner_ref, Some(descriptor.to_eqref())))?
                    .context("missing special method candidates")?
                    .rooted_array(&mut *caller)?
                    .context("invalid special method candidates")?,
            };
            let mut matched = false;
            for object in elements(caller, &declarations)? {
                let object = structure(caller, object)?.context("missing reflected method")?;
                let details = read_array(caller, &self.metadata, Some(object.to_eqref()))?;
                let [name, parameters, result, access] =
                    crate::runtime_cli::archive::object::rooted_elems(&details, &mut *caller)?
                        .try_into()
                        .ok()
                        .context("invalid reflected method metadata")?;
                let access = access
                    .unwrap_anyref()
                    .context("missing method modifiers")?
                    .to_unrooted(&*caller)?
                    .as_i31(&*caller)?
                    .context("invalid method modifiers")?
                    .get_i32();
                if !include_static && access & i32::from(dynamic_class::STATIC_ACCESS) != 0 {
                    continue;
                }
                if self.special_result.is_some()
                    && !include_static
                    && access & i32::from(dynamic_class::PRIVATE_ACCESS) != 0
                {
                    continue;
                }
                let name = guest_array(caller, name)?.context("missing reflected method name")?;
                let name = units(caller, &name)?;
                if search.is_some_and(|search| search.name != name) {
                    continue;
                }
                let parameters = guest_array(caller, parameters)?;
                let parameters = type_keys(caller, parameters)?
                    .context("missing reflected method parameter type")?;
                let key = MethodKey { name, parameters };
                if search.is_some_and(|search| *search != key) {
                    continue;
                }
                let result =
                    structure(caller, result)?.context("missing reflected method result type")?;
                let result_key = type_key(caller, result)?;
                if self
                    .special_result
                    .is_some_and(|requested| requested != result_key)
                {
                    continue;
                }
                let method = Method {
                    object,
                    owner,
                    interface,
                    concrete_default: interface
                        && access & i32::from(dynamic_class::ABSTRACT_ACCESS) == 0,
                    result,
                    result_key,
                };
                matched = true;
                self.merge(caller, methods.entry(key).or_default(), method)?;
            }
            if self.java8_lookup && search.is_some() && matched {
                if !interface {
                    break;
                }
                // Finish merging interfaces of the matching superclass only.
                floor = interface_base;
            }
            // Lookup stops at the first declaration along each inheritance path.
            if (!public && self.special_result.is_none()) || search.is_some() && matched {
                continue;
            }
            let siblings = pending.len();
            let base = if interface { interface_base } else { siblings };
            let interfaces = read_array(caller, &self.interfaces, owner_ref)?;
            for value in elements(caller, &interfaces)?.into_iter().rev() {
                let interface = structure(caller, value)?.context("missing superinterface")?;
                pending.push((interface, false, base));
            }
            if let Some(superclass) = self.superclass.call(&mut *caller, owner_ref)? {
                let superclass = superclass
                    .rooted_struct(&mut *caller)?
                    .context("invalid superclass mirror")?;
                if self.java8_lookup && search.is_none() {
                    // The Java 8 enumeration visits all direct superinterfaces first.
                    pending.insert(siblings, (superclass, include_static, 0));
                } else {
                    pending.push((superclass, include_static, 0));
                }
            }
        }
        Ok(methods)
    }

    fn merge<T>(
        &self,
        caller: &mut Caller<'_, T>,
        group: &mut Vec<Method>,
        method: Method,
    ) -> Result<()> {
        let mut index = 0;
        while let Some(existing) = group.get(index) {
            if existing.result_key == method.result_key {
                if self.overrides(caller, existing, &method)? {
                    return Ok(());
                }
                if self.overrides(caller, &method, existing)? {
                    group.remove(index);
                    continue;
                }
            }
            index += 1;
        }
        group.push(method);
        Ok(())
    }

    fn overrides<T>(
        &self,
        caller: &mut Caller<'_, T>,
        actual: &Method,
        other: &Method,
    ) -> Result<bool> {
        if actual.interface != other.interface {
            return Ok(!actual.interface);
        }
        self.is_assignable(caller, actual.owner, other.owner)
    }

    fn most_specific<T>(
        &self,
        caller: &mut Caller<'_, T>,
        group: &[Method],
    ) -> Result<Option<Object>> {
        let Some((mut best, remaining)) = group.split_first() else {
            return Ok(None);
        };
        for method in remaining {
            if method.result_key != best.result_key
                && self.is_assignable(caller, method.result, best.result)?
            {
                best = method;
            }
        }
        Ok(Some(best.object))
    }

    fn is_assignable<T>(
        &self,
        caller: &mut Caller<'_, T>,
        actual: Object,
        target: Object,
    ) -> Result<bool> {
        Ok(self
            .subtype
            .call(caller, (Some(actual.to_eqref()), Some(target.to_eqref())))?
            != 0)
    }
}

pub(super) fn read_array<T>(
    caller: &mut Caller<'_, T>,
    read: &ReadReference,
    owner: Reference,
) -> Result<GuestArray> {
    read.call(&mut *caller, owner)?
        .context("reflection callback returned null")?
        .rooted_array(&mut *caller)?
        .context("reflection callback did not return an array")
}

fn type_keys<T>(
    caller: &mut Caller<'_, T>,
    types: Option<GuestArray>,
) -> Result<Option<Vec<TypeKey>>> {
    let Some(types) = types else {
        return Ok(Some(Vec::new()));
    };
    let mut keys = Vec::with_capacity(types.len(&*caller)? as usize);
    for value in elements(caller, &types)? {
        let Some(class) = structure(caller, value)? else {
            return Ok(None);
        };
        keys.push(type_key(caller, class)?);
    }
    Ok(Some(keys))
}

fn type_key<T>(caller: &mut Caller<'_, T>, mut class: Object) -> Result<TypeKey> {
    let mut rank = 0;
    // Array mirrors created at runtime share an id. Include their element and rank.
    loop {
        let component =
            class.payload_field(&mut *caller, dynamic_class::MIRROR_COMPONENT as usize)?;
        let Some(component) = structure(caller, component)? else {
            break;
        };
        rank += 1;
        class = component;
    }
    let element = class
        .payload_field(caller, dynamic_class::MIRROR_ID as usize)?
        .unwrap_i32();
    Ok(TypeKey { element, rank })
}

pub(super) fn elements<T>(caller: &mut Caller<'_, T>, array: &GuestArray) -> Result<Vec<Val>> {
    crate::runtime_cli::archive::object::rooted_elems(array, caller)
}

pub(super) fn structure<T>(caller: &mut Caller<'_, T>, value: Val) -> Result<Option<Object>> {
    value
        .unwrap_anyref()
        .map(|reference| reference.rooted_struct(&mut *caller))
        .transpose()
        .map(Option::flatten)
}

pub(super) fn guest_array<T>(caller: &mut Caller<'_, T>, value: Val) -> Result<Option<GuestArray>> {
    value
        .unwrap_anyref()
        .map(|reference| reference.rooted_array(&mut *caller))
        .transpose()
        .map(Option::flatten)
}

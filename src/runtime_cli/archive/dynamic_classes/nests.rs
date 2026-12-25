//! Nest attributes and their resolution against the defining loader.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use std::collections::HashMap;

use unjw::wasm::{
    archive_runtime::MODULE,
    dynamic_class::{HIDDEN_NEST_HOST, MIRROR_CANONICAL_NAME, MIRROR_ID},
};
use wasmtime::{
    AsContextMut, Caller, Func, Linker, Rooted, ThrownException, Val, WeakGcRef, error::Context,
};

use super::{
    super::Runtime, GuestArray, Import, Object, Payload, Result, array, char_array, linkage,
    string_units, units,
};

type ByMirror<T> = HashMap<i32, Vec<(WeakGcRef, T)>>;
type State<T> = fn(&mut T) -> &mut Runtime;

#[derive(Default)]
pub(super) struct Nests {
    declarations: ByMirror<Declaration>,
    hosts: ByMirror<Option<WeakGcRef>>,
}

#[derive(Clone)]
struct Declaration {
    host: Option<String>,
    members: Vec<String>,
    loader: Option<WeakGcRef>,
}

struct Attributes {
    name: String,
    host: Option<String>,
    members: Vec<String>,
    loader: Option<Object>,
    load: Func,
}

impl Nests {
    pub(super) fn prune(&mut self) {
        self.declarations.retain(|_, entries| {
            entries.retain(|(class, _)| !class.is_cleared());
            !entries.is_empty()
        });
        self.hosts.retain(|_, entries| {
            entries.retain(|(class, _)| !class.is_cleared());
            !entries.is_empty()
        });
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>, state: State<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::RegisterNest.name(),
        move |mut caller: Caller<'_, T>,
              class: Object,
              loader: Option<Object>,
              host: Option<GuestArray>,
              members: GuestArray| {
            let host = host.map(|name| text(&mut caller, name)).transpose()?;
            let mut names = Vec::new();
            let members: Vec<_> = crate::runtime_cli::archive::object::rooted_elems(&members, &mut caller)?;
            for member in members {
                let name = member
                    .unwrap_anyref()
                    .context("missing nest member name")?
                    .rooted_array(&mut caller)?
                    .context("invalid nest member name")?;
                names.push(text(&mut caller, name)?);
            }
            let id = mirror_id(&mut caller, class)?;
            let loader = loader
                .map(|loader| WeakGcRef::new(&mut caller, loader.to_anyref()))
                .transpose()?;
            let class = WeakGcRef::new(&mut caller, class.to_anyref())?;
            state(caller.data_mut())
                .defined_classes
                .nests
                .declarations
                .entry(id)
                .or_default()
                .push((
                    class,
                    Declaration {
                        host,
                        members: names,
                        loader,
                    },
                ));
            Ok(())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::GetNestHost.name(),
        move |mut caller: Caller<'_, T>, class: Object, load: Option<Func>, chars: GuestArray| {
            nest_host(
                &mut caller,
                state,
                class,
                load.context("missing nest loader")?,
                &chars,
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::GetNestMembers.name(),
        move |mut caller: Caller<'_, T>,
              class: Object,
              load: Option<Func>,
              chars: GuestArray,
              classes: GuestArray,
              strict: i32| {
            let load = load.context("missing nest loader")?;
            let host = nest_host(&mut caller, state, class, load, &chars)?;
            let mut members = vec![Val::AnyRef(Some(host.to_anyref().into()))];
            if let Some(attributes) = attributes(&mut caller, state, host, load)? {
                for name in &attributes.members {
                    let member = match load_type(&mut caller, &attributes, name, &chars) {
                        Ok(member) => member,
                        Err(error) if strict == 0 && error.is::<ThrownException>() => {
                            caller.as_context_mut().take_pending_exception();
                            continue;
                        }
                        Err(error) => return Err(error),
                    };
                    let member_host = nest_host(&mut caller, state, member, load, &chars)?;
                    if Rooted::ref_eq(&caller, &host, &member_host)? {
                        members.push(Val::AnyRef(Some(member.to_anyref().into())));
                    } else if strict != 0 {
                        return Ok(None);
                    }
                }
            }
            array(&mut caller, &classes, &members).map(Some)
        },
    )?;
    Ok(())
}

fn nest_host<T>(
    caller: &mut Caller<'_, T>,
    state: State<T>,
    class: Object,
    load: Func,
    chars: &GuestArray,
) -> Result<Object> {
    let id = mirror_id(caller, class)?;
    if is_hidden(caller, state, id) {
        return Ok(hidden_nest_host(caller, class)?.unwrap_or(class));
    }
    let hosts = state(caller.data_mut())
        .defined_classes
        .nests
        .hosts
        .get(&id)
        .cloned();
    if let Some(hosts) = hosts
        && let Some(index) = find(caller, class, &hosts)?
    {
        // A loader can query the member's nest while it is loading the host.
        return match &hosts[index].1 {
            Some(host) => Ok(host
                .upgrade(&mut *caller)?
                .map(|host| host.rooted_struct(&mut *caller))
                .transpose()?
                .flatten()
                .unwrap_or(class)),
            None => Ok(class),
        };
    }
    let Some(attributes) = attributes(caller, state, class, load)? else {
        return Ok(class);
    };
    let Some(name) = attributes.host.as_deref() else {
        return Ok(class);
    };
    let entry = WeakGcRef::new(&mut *caller, class.to_anyref())?;
    let entries = &mut state(caller.data_mut()).defined_classes.nests.hosts;
    entries.entry(id).or_default().push((entry, None));
    let resolved = resolve_host(caller, state, &attributes, name, load, chars);
    let hosts = state(caller.data_mut()).defined_classes.nests.hosts[&id].clone();
    let index = find(caller, class, &hosts)?.context("missing nest resolution in progress")?;
    match resolved {
        Ok(host) => {
            let host = host.unwrap_or(class);
            let cached = WeakGcRef::new(&mut *caller, host.to_anyref())?;
            state(caller.data_mut())
                .defined_classes
                .nests
                .hosts
                .get_mut(&id)
                .expect("nest has a rooted member")[index]
                .1 = Some(cached);
            Ok(host)
        }
        Err(error) => {
            state(caller.data_mut())
                .defined_classes
                .nests
                .hosts
                .get_mut(&id)
                .expect("nest has a rooted member")
                .remove(index);
            Err(error)
        }
    }
}

fn resolve_host<T>(
    caller: &mut Caller<'_, T>,
    state: State<T>,
    member: &Attributes,
    name: &str,
    load: Func,
    chars: &GuestArray,
) -> Result<Option<Object>> {
    let host = match load_type(caller, member, name, chars) {
        Ok(host) => host,
        Err(error) if error.is::<ThrownException>() => {
            caller.as_context_mut().take_pending_exception();
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    let Some(host_attributes) = attributes(caller, state, host, load)? else {
        return Ok(None);
    };
    if package(&member.name) != package(&host_attributes.name)
        || !host_attributes.members.contains(&member.name)
    {
        return Ok(None);
    }
    let same_loader = match (member.loader, host_attributes.loader) {
        (Some(member), Some(host)) => Rooted::ref_eq(&*caller, &member, &host)?,
        (None, None) => true,
        _ => false,
    };
    Ok(same_loader.then_some(host))
}

fn attributes<T>(
    caller: &mut Caller<'_, T>,
    state: State<T>,
    class: Object,
    fallback_load: Func,
) -> Result<Option<Attributes>> {
    if let Some(id) = linkage::linkage_id(caller, state, class)? {
        if is_hidden(caller, state, id) {
            return Ok(None);
        }
        let metadata = state(caller.data_mut()).defined_classes.classes[&id]
            .class
            .clone();
        let host = metadata.nest_host().map(str::to_owned);
        let members = metadata.nest_members().to_vec();
        if host.is_none() && members.is_empty() {
            return Ok(None);
        }
        let (loader, load) = linkage::reflection_loader(caller, state, id)?;
        return Ok(Some(Attributes {
            name: metadata.name().to_owned(),
            host,
            members,
            loader: Some(loader),
            load: load.unwrap_or(fallback_load),
        }));
    }
    let id = mirror_id(caller, class)?;
    let declarations = state(caller.data_mut())
        .defined_classes
        .nests
        .declarations
        .get(&id)
        .cloned();
    let Some(declarations) = declarations else {
        return Ok(None);
    };
    let Some(index) = find(caller, class, &declarations)? else {
        return Ok(None);
    };
    let (_, declaration) = &declarations[index];
    let name = class.payload_field(&mut *caller, 2)?;
    let name = string_units(caller, name)?.context("missing nest class name")?;
    let loader = declaration
        .loader
        .as_ref()
        .map(|loader| {
            loader
                .upgrade(&mut *caller)?
                .context("unloaded nest class loader")?
                .rooted_struct(&mut *caller)?
                .context("invalid nest class loader")
        })
        .transpose()?;
    Ok(Some(Attributes {
        name: String::from_utf16_lossy(&name).replace('.', "/"),
        host: declaration.host.clone(),
        members: declaration.members.clone(),
        loader,
        load: fallback_load,
    }))
}

fn is_hidden<T>(caller: &mut Caller<'_, T>, state: State<T>, id: i32) -> bool {
    state(caller.data_mut())
        .defined_classes
        .classes
        .get(&id)
        .is_some_and(|definition| definition.class.is_hidden())
}

pub(super) fn hidden_nest_host<T>(
    caller: &mut Caller<'_, T>,
    class: Object,
) -> Result<Option<Object>> {
    let metadata = class.payload_field(&mut *caller, MIRROR_CANONICAL_NAME as usize)?;
    let Some(metadata) = metadata.unwrap_anyref() else {
        return Ok(None);
    };
    if let Some(data) = metadata.rooted_array(&mut *caller)? {
        let host = data.get(&mut *caller, HIDDEN_NEST_HOST)?;
        return host
            .unwrap_anyref()
            .map(|host| host.rooted_struct(&mut *caller))
            .transpose()
            .map(Option::flatten);
    }
    metadata.rooted_struct(&mut *caller)
}

fn load_type<T>(
    caller: &mut Caller<'_, T>,
    attributes: &Attributes,
    name: &str,
    chars: &GuestArray,
) -> Result<Object> {
    let name = char_array(caller, chars, name.encode_utf16())?;
    let mut result = [Val::AnyRef(None)];
    attributes.load.call(
        &mut *caller,
        &[
            Val::AnyRef(attributes.loader.map(|loader| loader.to_anyref()).map(Into::into)),
            Val::AnyRef(Some(name.to_anyref().into())),
        ],
        &mut result,
    )?;
    result[0]
        .unwrap_anyref()
        .context("nest class resolver returned null")?
        .rooted_struct(&mut *caller)?
        .context("invalid resolved nest class")
}

fn find<T, V>(
    caller: &mut Caller<'_, T>,
    class: Object,
    entries: &[(WeakGcRef, V)],
) -> Result<Option<usize>> {
    for (index, (candidate, _)) in entries.iter().enumerate() {
        if let Some(candidate) = candidate.upgrade(&mut *caller)?
            && Rooted::ref_eq(&*caller, &candidate, &class.to_anyref())?
        {
            return Ok(Some(index));
        }
    }
    Ok(None)
}

fn text<T>(caller: &mut Caller<'_, T>, name: GuestArray) -> Result<String> {
    Ok(String::from_utf16_lossy(&units(caller, &name)?))
}

fn mirror_id<T>(caller: &mut Caller<'_, T>, class: Object) -> Result<i32> {
    class
        .payload_field(caller, MIRROR_ID as usize)?
        .i32()
        .context("invalid nest class identifier")
}

fn package(name: &str) -> &str {
    name.rsplit_once('/').map_or("", |(package, _)| package)
}

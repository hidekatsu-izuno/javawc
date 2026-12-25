//! Member classes declared in class files and reachable through Java loaders.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use wasmtime::error::Context;

use super::{
    super::{Runtime, WasiAccess},
    Caller, Func, GuestArray, Import, Linker, MODULE, Object, Payload, Result, Val, array,
    class_resolution::Query,
    dynamic_class, linkage, string_units,
};

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ReadDeclaredMemberClasses.name(),
        move |mut caller: Caller<'_, T>,
              owner: Object,
              fallback: GuestArray,
              chars: GuestArray,
              result: GuestArray,
              loader: Option<Object>,
              resolve: Option<Func>,
              access: Option<Func>,
              cache: Option<Func>| {
            let query = Query::new(state, wasi, owner, chars, [resolve, access, cache])?;
            let mut members = Vec::new();
            if let Some(id) = linkage::linkage_id(&mut caller, state, owner)? {
                let class = state(caller.data_mut()).defined_classes.classes[&id]
                    .class
                    .clone();
                for (index, name) in class.declared_member_classes() {
                    let member = query.resolve(&mut caller, id, *index, name, class.target())?;
                    members.push(Val::AnyRef(Some(member.to_anyref().into())));
                }
            } else {
                let names: Vec<_> = crate::runtime_cli::archive::object::rooted_elems(&fallback, &mut caller)?;
                for name in names {
                    let name =
                        string_units(&mut caller, name)?.context("missing member class name")?;
                    let member = query.lookup(&mut caller, loader, name)?;
                    members.push(Val::AnyRef(Some(member.to_anyref().into())));
                }
            }
            array(&mut caller, &result, &members)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ReadPublicMemberClasses.name(),
        |mut caller: Caller<'_, T>,
         mut owner: Object,
         result: GuestArray,
         declared: Option<Func>| {
            let declared = declared.context("missing declared member class query")?;
            let mut public = Vec::new();
            loop {
                let mut members = [Val::AnyRef(None)];
                declared.call(
                    &mut caller,
                    &[Val::AnyRef(Some(owner.to_anyref().into()))],
                    &mut members,
                )?;
                let members = members[0]
                    .unwrap_anyref()
                    .context("missing member class array")?
                    .rooted_array(&mut caller)?
                    .context("invalid member class array")?;
                let members: Vec<_> = crate::runtime_cli::archive::object::rooted_elems(&members, &mut caller)?;
                for member in members {
                    let flags = as_class(&mut caller, member)?
                        .payload_field(&mut caller, dynamic_class::MIRROR_MODIFIERS as usize)?
                        .unwrap_i32();
                    if flags & i32::from(dynamic_class::PUBLIC_ACCESS) != 0 {
                        public.push(member);
                    }
                }
                let parent =
                    owner.payload_field(&mut caller, dynamic_class::MIRROR_SUPERCLASS as usize)?;
                if parent.anyref().flatten().is_none() {
                    break;
                }
                owner = as_class(&mut caller, parent)?;
            }
            array(&mut caller, &result, &public)
        },
    )?;
    Ok(())
}

fn as_class<T>(caller: &mut Caller<'_, T>, value: Val) -> Result<Object> {
    value
        .unwrap_anyref()
        .context("missing member class mirror")?
        .rooted_struct(caller)?
        .context("invalid member class mirror")
}

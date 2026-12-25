//! Runtime resolution of class entries in an owner's constant pool.

use crate::runtime_cli::archive::object::RootedGcExt as _;
use std::sync::Arc;

use unjw::java::JavaVersion;
use wasmtime::error::Context;

use super::{
    super::{Runtime, WasiAccess},
    AsContextMut, Caller, Func, GuestArray, Import, Linker, MODULE, Object, Result,
    ThrownException, Val, WeakGcRef, array_classes, char_array, linkage,
    resolution_errors::SavedError,
};

#[derive(Clone)]
pub(super) enum Binding {
    Resolved(WeakGcRef),
    Failed(Arc<SavedError>),
}

pub(super) struct Query<T> {
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
    owner: Object,
    chars: GuestArray,
    load: Func,
    access: Func,
    classify_error: Func,
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::ResolveClassConstant.name(),
        move |mut caller: Caller<'_, T>,
              owner: Object,
              index: i32,
              chars: GuestArray,
              load: Option<Func>,
              access: Option<Func>,
              classify: Option<Func>| {
            let id = linkage::linkage_id(&mut caller, state, owner)?
                .context("missing class constant owner")?;
            let index = u16::try_from(index)
                .ok()
                .filter(|&index| index != 0)
                .context("invalid class constant index")?;
            let class = state(caller.data_mut()).defined_classes.classes[&id]
                .class
                .clone();
            let name = class
                .class_symbol(index)
                .map_err(|error| wasmtime::format_err!("{error:#}"))?;
            let query = Query::new(state, wasi, owner, chars, [load, access, classify])?;
            query.resolve(&mut caller, id, index, &name, class.target())
        },
    )?;
    Ok(())
}

impl<T: 'static> Query<T> {
    pub(super) fn new(
        state: fn(&mut T) -> &mut Runtime,
        wasi: WasiAccess<T>,
        owner: Object,
        chars: GuestArray,
        [load, access, classify_error]: [Option<Func>; 3],
    ) -> Result<Self> {
        Ok(Self {
            state,
            wasi,
            owner,
            chars,
            load: load.context("missing symbolic class loader")?,
            access: access.context("missing symbolic class access check")?,
            classify_error: classify_error.context("missing symbolic class error classifier")?,
        })
    }

    pub(super) fn resolve(
        &self,
        caller: &mut Caller<'_, T>,
        id: i32,
        index: u16,
        name: &str,
        release: JavaVersion,
    ) -> Result<Object> {
        if let Some(class) = self.cached(caller, id, index, release)? {
            return Ok(class);
        }
        let (loader, origin) =
            linkage::symbolic_loader(caller, self.state, id, name.starts_with('['))?;
        let outcome = self.load(
            caller,
            Some(loader),
            name.encode_utf16(),
            origin.unwrap_or(self.load),
        );
        match outcome {
            Ok(class) => {
                if let Some(class) = self.cached(caller, id, index, release)? {
                    return Ok(class);
                }
                let mirror = WeakGcRef::new(&mut *caller, class.to_anyref())?;
                self.save(caller, id, index, Binding::Resolved(mirror))?;
                Ok(class)
            }
            Err(error) if error.is::<ThrownException>() => {
                let exception = caller
                    .as_context_mut()
                    .take_pending_exception()
                    .context("missing symbolic class resolution exception")?;
                if let Some(class) = self.cached(caller, id, index, release)? {
                    return Ok(class);
                }
                let mut throwable = exception.field(&*caller, 0)?;
                throwable.ensure_rooted(&mut *caller)?;
                let mut classified = [Val::AnyRef(None)];
                self.classify_error.call(
                    &mut *caller,
                    &[throwable, Val::I32(0)],
                    &mut classified,
                )?;
                if classified[0].anyref().flatten().is_some() {
                    let classify = array_classes::object_classifier(caller)
                        .context("missing resolution exception class lookup")?;
                    let tag = exception.tag(&mut *caller)?;
                    let error =
                        SavedError::capture(caller, classify, throwable, name, release, tag)?;
                    self.save(caller, id, index, Binding::Failed(Arc::new(error)))?;
                }
                caller.as_context_mut().throw(exception)
            }
            Err(error) => Err(error),
        }
    }

    pub(super) fn lookup(
        &self,
        caller: &mut Caller<'_, T>,
        loader: Option<Object>,
        name: impl IntoIterator<Item = u16>,
    ) -> Result<Object> {
        self.load(caller, loader, name, self.load)
    }

    fn load(
        &self,
        caller: &mut Caller<'_, T>,
        loader: Option<Object>,
        name: impl IntoIterator<Item = u16>,
        load: Func,
    ) -> Result<Object> {
        let name = char_array(caller, &self.chars, name)?;
        let mut found = [Val::AnyRef(None)];
        load.call(
            &mut *caller,
            &[
                Val::AnyRef(loader.map(|loader| loader.to_anyref()).map(Into::into)),
                Val::AnyRef(Some(name.to_anyref().into())),
            ],
            &mut found,
        )?;
        found[0].ensure_rooted(&mut *caller)?;
        self.access.call(
            &mut *caller,
            &[Val::AnyRef(Some(self.owner.to_anyref().into())), found[0]],
            &mut [],
        )?;
        found[0]
            .unwrap_anyref()
            .context("missing resolved class mirror")?
            .rooted_struct(caller)?
            .context("invalid resolved class mirror")
    }

    fn cached(
        &self,
        caller: &mut Caller<'_, T>,
        id: i32,
        index: u16,
        release: JavaVersion,
    ) -> Result<Option<Object>> {
        let found = (self.state)(caller.data_mut()).defined_classes.classes[&id]
            .class_resolutions
            .get(&index)
            .cloned();
        match found {
            Some(Binding::Resolved(mirror)) => mirror
                .upgrade(&mut *caller)?
                .map(|mirror| {
                    mirror
                        .rooted_struct(&mut *caller)?
                        .context("invalid cached class mirror")
                })
                .transpose(),
            Some(Binding::Failed(error)) => {
                error.throw(caller, self.state, self.wasi, &self.chars, release)
            }
            None => Ok(None),
        }
    }

    fn save(
        &self,
        caller: &mut Caller<'_, T>,
        id: i32,
        index: u16,
        binding: Binding,
    ) -> Result<()> {
        (self.state)(caller.data_mut())
            .defined_classes
            .classes
            .get_mut(&id)
            .context("missing symbolic class owner")?
            .class_resolutions
            .insert(index, binding);
        Ok(())
    }
}

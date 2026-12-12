//! Resolve Lookup.findSpecial against reachable callers and their supertypes.
//! The selected target uses the same non-virtual adapter as REF_invokeSpecial.
use super::*;
use crate::java::classfile::{MethodHandle, PRIVATE, PUBLIC};
use crate::wasm::bytecode::{
    classes::{MissingRuntimeClass, OBJECT},
    constant_dynamic,
    exceptions::{self, LinkageFailure, TAG},
    reflection::Kind,
};
use std::collections::BTreeSet;

pub(in crate::wasm::bytecode) const FIND: &str = "(Ljava/lang/Class;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/Class;)Ljava/lang/invoke/MethodHandle;";

#[derive(Eq, Ord, PartialEq, PartialOrd)]
struct Scope {
    caller: Option<u32>,
    owner: Option<u32>,
    name: Option<String>,
}

#[derive(Default)]
pub(in crate::wasm::bytecode) struct Registry {
    pub(in crate::wasm::bytecode) reflected: bool,
    scopes: BTreeSet<Scope>,
    scanned: BTreeSet<(u32, u32, Option<String>)>,
    candidates: Vec<W<'static>>,
    pages: Vec<Vec<W<'static>>>,
}

impl Registry {
    pub(in crate::wasm::bytecode) fn query(
        &mut self,
        caller: Option<u32>,
        owner: Option<u32>,
        name: Option<String>,
    ) {
        self.scopes.insert(Scope {
            caller,
            owner,
            name,
        });
    }

    pub(in crate::wasm::bytecode) fn expand<R: Read + Seek>(
        &mut self,
        linker: &mut Linker<R>,
    ) -> Result<()> {
        if self.scopes.is_empty() {
            return Ok(());
        }
        for caller in linker.reflected_classes() {
            // A constant specialCaller narrows lookup to a single class.
            if linker.classes.file(caller).is_none()
                || !self
                    .scopes
                    .iter()
                    .any(|scope| scope.caller.is_none_or(|id| id == caller))
            {
                continue;
            }
            let owners: BTreeSet<_> = linker
                .classes
                .ancestors(caller)
                .chain(linker.classes.superinterfaces(caller).iter().copied())
                .collect();
            for owner in owners {
                let mut names = BTreeSet::new();
                for scope in &self.scopes {
                    let name = &scope.name;
                    if scope.caller.is_some_and(|id| id != caller)
                        || scope.owner.is_some_and(|id| id != owner)
                    {
                        continue;
                    }
                    if self.scanned.contains(&(caller, owner, None)) {
                        break;
                    }
                    if self.scanned.insert((caller, owner, name.clone())) {
                        names.insert(name.clone());
                    }
                }
                if names.is_empty() {
                    continue;
                }
                let mut signatures = BTreeSet::new();
                let bases: Vec<_> = linker
                    .classes
                    .ancestors(owner)
                    .chain(linker.classes.superinterfaces(owner).iter().copied())
                    .collect();
                for base in bases {
                    for (access, target) in linker.reflected_declarations(base, Kind::Method) {
                        // A superinterface contributes only inheritable methods.
                        // Keep direct declarations for lookup access checks.
                        if base != owner
                            && linker.classes.is_interface(base)
                            && access & (PRIVATE | STATIC) != 0
                        {
                            continue;
                        }
                        // Interface method resolution only considers public instance
                        // methods of Object (JVMS 5.4.3.4).
                        if base == OBJECT
                            && linker.classes.is_interface(owner)
                            && (access & (PUBLIC | STATIC)) != PUBLIC
                        {
                            continue;
                        }
                        if names.contains(&None) || names.contains(&Some(target.name.clone())) {
                            signatures.insert((target.name, target.descriptor));
                        }
                    }
                }
                // Test class identity once per group. A page may end in the
                // middle of a large class, so reopen the guard on the next page.
                let mut guarded = false;
                for (name, descriptor) in signatures {
                    let handle = MethodHandle {
                        kind: 7,
                        interface: linker.classes.is_interface(owner),
                        target: MethodRef {
                            class: linker.classes.name(owner).to_owned(),
                            name,
                            descriptor,
                        },
                    };
                    let ty = match linker.method_type_constant(caller, &handle.target.descriptor) {
                        Ok(ty) => ty,
                        // Unavailable types cannot occur in a matching MethodType.
                        Err(error)
                            if error.is::<LinkageFailure>()
                                || error.is::<MissingRuntimeClass>() =>
                        {
                            continue;
                        }
                        Err(error) => return Err(error),
                    };
                    if !guarded {
                        self.candidates.extend([
                            W::Block(BlockType::Empty),
                            W::LocalGet(4),
                            W::Call(linker.class_mirror(caller).1),
                            W::RefEq,
                            W::I32Eqz,
                            W::BrIf(0),
                            W::LocalGet(1),
                            W::Call(linker.class_mirror(owner).1),
                            W::RefEq,
                            W::I32Eqz,
                            W::BrIf(0),
                        ]);
                        guarded = true;
                    }
                    candidate(caller, ty, handle, linker, &mut self.candidates)?;
                    if self.candidates.len() >= 8192 {
                        self.candidates.push(W::End);
                        guarded = false;
                        self.pages.push(std::mem::take(&mut self.candidates));
                    }
                }
                if guarded {
                    self.candidates.push(W::End);
                }
            }
        }
        Ok(())
    }

    pub(in crate::wasm::bytecode) fn finish(
        self,
        mut prefix: Vec<W<'static>>,
        missing: [u32; 2],
        mut register: impl FnMut(usize, Body) -> u32,
    ) -> Body {
        // Each page returns the matching handle, throws a linkage exception,
        // or returns null to continue the search in the next page.
        for (index, mut code) in self.pages.into_iter().enumerate() {
            code.extend([W::RefNull(NULL_REF), W::End]);
            let page = register(index, Body::new([PAYLOAD], code));
            prefix.extend((0..5).map(W::LocalGet));
            prefix.extend([
                W::Call(page),
                W::LocalTee(5),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(5),
                W::Return,
                W::End,
            ]);
        }
        prefix.extend(self.candidates);
        prefix.extend(exceptions::new_throwable(
            missing[0],
            W::StructNewDefault(missing[1]),
            W::RefNull(NULL_REF),
            true,
        ));
        prefix.push(W::Throw(TAG));
        prefix.push(W::End);
        Body::new([PAYLOAD], prefix)
    }
}

pub(in crate::wasm::bytecode) fn prepare<R: Read + Seek>(
    lookup: u32,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let mut code = Vec::new();
    for arg in 0..=4 {
        nonnull(arg, linker, &mut code);
    }
    field(lookup, super::super::lookup::MODES, 0, &mut code);
    code.extend([
        W::I32Const(i32::from(PRIVATE)),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalAccessException, linker, &mut code);
    code.push(W::End);
    field(lookup, super::super::lookup::LOOKUP_CLASS, 0, &mut code);
    code.extend([W::LocalGet(4), W::RefEq]);
    if linker.classes.target_release() >= 9 {
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(Builtin::Class, "isInterface", "()Z", linker)?),
            W::I32Or,
        ]);
    }
    code.extend([
        W::LocalGet(1),
        W::LocalGet(4),
        W::Call(virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            linker,
        )?),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalAccessException, linker, &mut code);
    code.extend([
        W::End,
        W::LocalGet(2),
        W::Call(concat::word("<", linker)),
        W::Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            linker,
        )?),
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::NoSuchMethodException, linker, &mut code);
    code.push(W::End);
    Ok(code)
}

fn candidate<R: Read + Seek>(
    caller: u32,
    ty: u32,
    handle: MethodHandle,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let target = constant_dynamic::direct_handle(caller, &handle, linker);
    code.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(2),
        W::Call(concat::word(&handle.target.name, linker)),
        W::Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(3),
        W::Call(ty),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(0),
    ]);
    match target {
        Ok((ty, adapter, varargs)) => {
            direct::new_handle(ty, adapter, varargs, 5, linker, code);
            code.push(W::Return);
        }
        Err(error) => {
            let failure = error.downcast::<LinkageFailure>()?;
            let error = if failure.class == Builtin::NoSuchMethodError {
                Builtin::NoSuchMethodException
            } else {
                Builtin::IllegalAccessException
            };
            code.extend(exceptions::new_throwable(
                linker.exception(error),
                W::StructNewDefault(linker.exception(failure.class)),
                W::RefNull(NULL_REF),
                true,
            ));
            code.push(W::Throw(TAG));
        }
    }
    code.push(W::End);
    Ok(())
}

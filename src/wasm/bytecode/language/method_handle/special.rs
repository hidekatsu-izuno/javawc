//! Resolve Lookup.findSpecial against reachable callers and their supertypes.
//! The selected target uses the same non-virtual adapter as REF_invokeSpecial.
use super::*;
use crate::java::classfile::{BRIDGE, MethodHandle, PRIVATE, PUBLIC, SYNTHETIC};
use crate::wasm::bytecode::{
    classes::{MissingRuntimeClass, OBJECT},
    constant_dynamic,
    exceptions::{self, LinkageFailure, TAG},
    reflection::Kind,
};
use std::collections::BTreeSet;

// An ambiguous default has a public synthetic bridge on the requested
// owner. The target stores [reflective declaration, bridge owner].
pub(super) const CONFLICT_FLAGS: i32 = (PUBLIC | BRIDGE | SYNTHETIC) as i32;

pub(super) fn is_conflict(handle: u32, local: u32, code: &mut Vec<W<'static>>) {
    field(handle, KIND, local, code);
    // Both virtual and special conflicts carry [declaration, symbolic owner].
    // Only the special form bypasses a receiver override.
    code.extend([
        W::I32Const(member::VIRTUAL_METHOD),
        W::I32Sub,
        W::I32Const(member::SPECIAL_METHOD - member::VIRTUAL_METHOD),
        W::I32LeU,
    ]);
    field(handle, TARGET, local, code);
    code.extend([
        W::RefTestNonNull(crate::wasm::bytecode::arrays::ARRAY_HEAP),
        W::I32And,
    ]);
}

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
    defined: Vec<W<'static>>,
    access_locals: Vec<ValType>,
    scanned: BTreeSet<(u32, u32, Option<String>)>,
    candidates: Vec<W<'static>>,
    pages: Vec<Vec<W<'static>>>,
}

// Extra parameters of archive search helpers when runtime definitions
// are reachable. A null receiver denotes an ordinary linked caller.
const RECEIVER: u32 = 5;
const RESOLVE_ONLY: u32 = 6;

impl Registry {
    pub(in crate::wasm::bytecode) fn has_runtime_callers(&self) -> bool {
        !self.defined.is_empty()
    }

    fn page_params(&self) -> u32 {
        if self.has_runtime_callers() {
            RESOLVE_ONLY + 1
        } else {
            RECEIVER
        }
    }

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

    // A runtime hierarchy can include archive interfaces. Keep only
    // declarations from linked class files and retain known name bounds.
    pub(in crate::wasm::bytecode) fn register_declarations<R: Read + Seek>(
        &self,
        linker: &Linker<R>,
        reflection: &mut crate::wasm::bytecode::reflection::Registry,
    ) {
        if !linker.uses_runtime_modules() || !self.scopes.iter().any(|scope| scope.caller.is_none())
        {
            return;
        }
        let names: Option<BTreeSet<String>> = self
            .scopes
            .iter()
            .filter(|scope| scope.caller.is_none())
            .map(|scope| scope.name.clone())
            .collect();
        let owners = linker
            .reflected_classes()
            .into_iter()
            .filter(|owner| linker.classes.file(*owner).is_some())
            .collect();
        reflection.query(Kind::Method, Some(owners), names);
    }

    pub(in crate::wasm::bytecode) fn expand<R: Read + Seek>(
        &mut self,
        linker: &mut Linker<R>,
    ) -> Result<()> {
        if self.scopes.is_empty() {
            return Ok(());
        }
        // Class definition can become reachable after findSpecial has
        // already been linked. Rebuild earlier groups once in that case.
        if self.defined.is_empty() && linker.uses_runtime_modules() {
            self.access_locals = defined_caller(linker, &mut self.defined)?;
            self.scanned.clear();
            self.candidates.clear();
            self.pages.clear();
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
                    // A runtime caller can select an override in the first
                    // linked superclass below a constant symbolic owner.
                    let intermediate = !self.defined.is_empty()
                        && scope.caller.is_none()
                        && caller == owner
                        && scope
                            .owner
                            .is_some_and(|base| linker.classes.is_subclass(owner, base));
                    if scope.caller.is_some_and(|id| id != caller)
                        || (!intermediate && scope.owner.is_some_and(|id| id != owner))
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
                    candidate(
                        caller,
                        ty,
                        handle,
                        self.page_params(),
                        linker,
                        &mut self.candidates,
                    )?;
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
        let page_count = self.pages.len();
        let temp = self.page_params();
        let mut archive = Vec::new();
        // Each page returns the matching handle, throws a linkage exception,
        // or returns null to continue the search in the next page.
        for (index, mut code) in self.pages.into_iter().enumerate() {
            code.extend([W::RefNull(NULL_REF), W::End]);
            let page = register(index, Body::new([PAYLOAD], code));
            archive.extend((0..temp).map(W::LocalGet));
            archive.extend([
                W::Call(page),
                W::LocalTee(temp),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(temp),
                W::Return,
                W::End,
            ]);
        }
        archive.extend(self.candidates);
        archive.extend(exceptions::new_throwable(
            missing[0],
            W::StructNewDefault(missing[1]),
            W::RefNull(NULL_REF),
            true,
        ));
        archive.push(W::Throw(TAG));
        archive.push(W::End);
        if self.defined.is_empty() {
            prefix.extend(archive);
            return Body::new([PAYLOAD], prefix);
        }
        // Share the archive search between ordinary calls and both phases
        // of runtime superclass resolution, including paginated candidates.
        let search = register(page_count, Body::new([PAYLOAD], archive));
        prefix.extend(self.defined);
        prefix.extend([
            W::Call(search),
            W::End, // resolved handle
            W::LocalSet(5),
            W::LocalGet(PENDING_PARENT),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(5),
            W::Return,
            W::End,
            W::LocalGet(PENDING_PARENT),
            W::LocalSet(1),
            W::RefNull(NULL_REF),
            W::LocalSet(PENDING_PARENT),
            W::Br(0),
            W::End, // superclass selection
            W::End, // runtime-defined caller
        ]);
        prefix.extend((0..5).map(W::LocalGet));
        prefix.extend([
            W::RefNull(NULL_REF),
            W::I32Const(0),
            W::Call(search),
            W::End,
        ]);
        Body::new(
            [PAYLOAD, ValType::I32]
                .into_iter()
                .chain(self.access_locals),
            prefix,
        )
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

// The shared Lookup access checks use slots 9 onwards. Keep the pending
// superclass separate from their receiver and temporary slots.
const PENDING_PARENT: u32 = 7;

fn runtime_definition<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    use crate::wasm::dynamic_class::{CLASS_ID_BASE, MIRROR_ID};
    field(
        linker.builtin_instance(Builtin::Class),
        MIRROR_ID,
        local,
        code,
    );
    code.extend([
        W::LocalTee(6),
        W::I32Const(CLASS_ID_BASE),
        W::I32GeS,
        W::LocalGet(6),
        W::I32Const(i32::MAX),
        W::I32Ne,
        W::I32And,
    ]);
}

// A runtime definition has no entry in the archive candidate table.
// Keep its declared method mirror for both exact invocation and reflectAs.
fn defined_caller<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use super::super::var_handle::fields::policy;
    linker.handle_features.defined_special = true;
    let interfaces = linker.classes.load("[Ljava/lang/Class;")?;
    let superclass = virtual_call(
        Builtin::Class,
        "getSuperclass",
        "()Ljava/lang/Class;",
        linker,
    )?;
    runtime_definition(4, linker, code);
    code.extend([
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(1),
        W::RefEq,
        W::BrIf(0),
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Class, "isInterface", "()Z", linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        // Resolve the requested reference first. Only a successful lookup
        // permits selection to restart at the caller's immediate superclass.
        W::LocalGet(4),
        W::Call(superclass),
        W::LocalTee(5),
        W::LocalGet(1),
        W::RefEq,
        W::BrIf(1),
        W::LocalGet(5),
        W::LocalSet(PENDING_PARENT),
        W::Br(1),
        W::End,
        // An interface must be listed directly on the caller.
        W::LocalGet(4),
        W::Call(virtual_call(
            Builtin::Class,
            "getInterfaces",
            "()[Ljava/lang/Class;",
            linker,
        )?),
        W::LocalTee(5),
        cast(interfaces),
        W::ArrayLen,
        W::LocalSet(6),
        W::Loop(BlockType::Empty),
        W::LocalGet(6),
        W::If(BlockType::Empty),
        W::LocalGet(5),
        cast(interfaces),
        W::LocalGet(6),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(6),
        W::ArrayGet(interfaces),
        W::LocalGet(1),
        W::RefEq,
        W::BrIf(2),
        W::Br(1),
        W::End,
        W::End,
    ]);
    throw(Builtin::IllegalAccessException, linker, code);
    code.extend([
        W::End,
        W::Loop(BlockType::Empty),
        W::Block(BlockType::Result(PAYLOAD)),
        W::Loop(BlockType::Empty),
    ]);
    runtime_definition(1, linker, code);
    code.push(W::If(BlockType::Empty));
    let lookup = linker.classes.load_builtin(super::super::lookup::BUILTIN);
    let mut locals = vec![PAYLOAD, PAYLOAD];
    locals.extend(policy::reference_access(lookup, 8, linker, code)?);
    // Resolve the entire descriptor across both class and interface
    // paths. The declaring mirror determines the non-virtual entry point.
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "parameterArray",
            "()[Ljava/lang/Class;",
            linker,
        )?),
        W::LocalGet(3),
        W::Call(virtual_call(
            method_type::BUILTIN,
            "returnType",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(linker.runtime_special_method()),
        W::LocalTee(5),
        W::RefTestNonNull(crate::wasm::bytecode::arrays::ARRAY_HEAP),
        W::If(BlockType::Empty),
        W::I32Const(CONFLICT_FLAGS),
        W::LocalSet(6),
        W::Else,
        W::LocalGet(5),
        W::Call(virtual_call(
            Builtin::Method,
            "getDeclaringClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::LocalSet(8),
    ]);
    runtime_definition(8, linker, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(8),
        W::LocalSet(1),
        W::Br(2),
        W::End,
        W::LocalGet(5),
        W::Call(virtual_call(
            Builtin::Method,
            "getModifiers",
            "()I",
            linker,
        )?),
        W::LocalTee(6),
        W::I32Const(i32::from(STATIC)),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalAccessException, linker, code);
    code.push(W::End);
    policy::member_access([6, 8, 8, 8], false, None, linker, code)?;
    // A symbolic declaration may be abstract. A concrete implementation
    // is required only after selection has reached the immediate parent.
    code.extend([
        W::LocalGet(5),
        W::LocalGet(PENDING_PARENT),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(3),
        W::Drop,
        W::LocalGet(6),
        W::I32Const(i32::from(crate::java::classfile::ABSTRACT)),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalAccessException, linker, code);
    code.push(W::End);
    member::grant_access(5, linker, code);
    code.push(W::End);
    code.extend([
        W::LocalGet(3),
        W::I32Const(0),
        W::LocalGet(4),
        W::ArrayNewFixed {
            array_type_index: interfaces,
            array_size: 1,
        },
        W::Call(virtual_call(
            method_type::BUILTIN,
            "insertParameterTypes",
            "(I[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalGet(5),
        W::I32Const(member::SPECIAL_METHOD),
    ]);
    varargs::finish_member(6, 5, linker, code);
    code.extend([
        W::Br(2), // resolved runtime member
        W::End,
        W::End,
        // Select an archive adapter as if the owner were the caller, but
        // check access with the original Lookup and preserve the receiver.
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(1),
        W::LocalGet(4),
        W::LocalGet(PENDING_PARENT),
        W::RefIsNull,
        W::I32Eqz,
    ]);
    Ok(locals)
}

// Shared by all archive candidates. The symbolic reference class (1)
// can differ from the class that actually declares the method (2).
pub(in crate::wasm::bytecode) fn check_access<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    use super::super::var_handle::fields::policy;
    let lookup = linker.classes.load_builtin(super::super::lookup::BUILTIN);
    let class = Value::Ref(linker.classes.load_builtin(Builtin::Class));
    let signature = Signature {
        params: vec![Value::Ref(lookup), class, class, Value::Int],
        result: None,
    };
    let mut code = Vec::new();
    // The common lookup policy reserves locals starting at slot 9.
    let mut locals = vec![PAYLOAD; 5];
    locals.extend(policy::reference_access(lookup, 8, linker, &mut code)?);
    policy::member_access([3, 2, 7, 8], false, None, linker, &mut code)?;
    code.push(W::End);
    Ok((signature, Body::new(locals, code)))
}

fn candidate<R: Read + Seek>(
    caller: u32,
    ty: u32,
    handle: MethodHandle,
    temp: u32,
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
    let runtime = temp > RESOLVE_ONLY && linker.classes.name(caller) == handle.target.class;
    if runtime
        && (target.is_ok()
            || target.as_ref().is_err_and(|error| {
                error
                    .downcast_ref::<LinkageFailure>()
                    .is_some_and(|failure| failure.class == Builtin::AbstractMethodError)
            }))
    {
        code.extend([
            W::LocalGet(RECEIVER),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        if let Some((declaration, flags)) = linker.special_target_access(caller, &handle.target) {
            code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(linker.class_mirror(declaration).1),
                W::I32Const(i32::from(flags)),
                W::Call(linker.check_special_access()),
                // A non-null result distinguishes success from a page miss.
                W::LocalGet(RESOLVE_ONLY),
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Return,
                W::End,
            ]);
        } else {
            throw(Builtin::IllegalAccessException, linker, code);
        }
        code.push(W::End);
    }
    match target {
        Ok((ty, adapter, varargs)) => {
            if runtime {
                code.extend([
                    W::LocalGet(RECEIVER),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(ty),
                    W::Else,
                    W::LocalGet(3),
                    W::I32Const(0),
                    W::LocalGet(RECEIVER),
                    W::ArrayNewFixed {
                        array_type_index: linker.classes.load("[Ljava/lang/Class;")?,
                        array_size: 1,
                    },
                    W::Call(virtual_call(
                        method_type::BUILTIN,
                        "insertParameterTypes",
                        "(I[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
                        linker,
                    )?),
                    W::End,
                ]);
            } else {
                code.push(W::Call(ty));
            }
            if let Some((owner, first)) = linker.special_conflict(caller, &handle.target, adapter) {
                linker.handle_features.conflicting_special = true;
                let mut declaration = handle;
                declaration.interface = true;
                declaration.target.class = linker.classes.name(first).to_owned();
                let (_, mirror, _) = constant_dynamic::direct_handle(first, &declaration, linker)?;
                // Keep only the adapter index until reflectAs is actually linked.
                code.extend([
                    W::I32Const(mirror as i32),
                    W::RefI31,
                    W::Call(linker.class_mirror(owner).1),
                    W::ArrayNewFixed {
                        array_type_index: linker.classes.load("[Ljava/lang/Object;")?,
                        array_size: 2,
                    },
                    W::I32Const(member::SPECIAL_METHOD),
                    W::I32Const(0),
                    W::RefNull(NULL_REF),
                    W::StructNew(linker.builtin_instance(HANDLE)),
                ]);
            } else {
                direct::new_typed_handle(adapter, varargs, temp, linker, code);
            }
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

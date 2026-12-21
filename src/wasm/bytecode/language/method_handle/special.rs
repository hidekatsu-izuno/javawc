//! Resolve Lookup.findSpecial against reachable callers and their supertypes.
//! The selected target uses the same non-virtual adapter as REF_invokeSpecial.
use super::*;
use crate::java::classfile::{BRIDGE, MethodHandle, PRIVATE, PUBLIC, SYNTHETIC};
use crate::wasm::bytecode::{
    classes::MissingRuntimeClass,
    constant_dynamic,
    exceptions::{self, LinkageFailure, TAG},
    reflection::Kind,
};
use std::collections::{BTreeMap, BTreeSet};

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
    scanned: BTreeSet<usize>,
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

    // Only register declarations. In particular, do not cross each
    // caller with every method inherited from each symbolic owner.
    pub(in crate::wasm::bytecode) fn expand<R: Read + Seek>(
        &mut self,
        linker: &mut Linker<R>,
        reflection: &mut crate::wasm::bytecode::reflection::Registry,
    ) -> Result<()> {
        if self.scopes.is_empty() && !self.reflected {
            return reflection.expand(linker);
        }
        // Keep names attached to their own lookup site. A single unknown
        // name on one interface must not widen unrelated constant lookups.
        let mut bounds = BTreeMap::<_, Option<BTreeSet<String>>>::new();
        for scope in &self.scopes {
            let names = bounds
                .entry((scope.caller, scope.owner))
                .or_insert_with(|| Some(BTreeSet::new()));
            if let Some(name) = &scope.name {
                if let Some(names) = names {
                    names.insert(name.clone());
                }
            } else {
                *names = None;
            }
        }
        if self.reflected {
            if let Some(names) = bounds.entry((None, None)).or_insert_with(|| Some(BTreeSet::new())) {
                names.extend(
                    reflection
                        .members
                        .iter()
                        .filter(|m| m.kind == Kind::Method && m.access & STATIC == 0)
                        .map(|m| m.reference.name.clone()),
                );
            }
        }
        let reflected = linker.reflected_classes();
        let mut queries = Vec::new();
        for ((caller, owner), names) in bounds {
            let mut owners = BTreeSet::new();
            let mut include = |class| {
                owners.extend(linker.classes.ancestors(class));
                owners.extend(linker.classes.superinterfaces(class).iter().copied());
            };
            if let Some(owner) = owner {
                include(owner);
            }
            // Interface resolution starts at the named interface. Class
            // resolution may select a declaration in an intermediate parent.
            if !owner.is_some_and(|id| linker.classes.is_interface(id)) {
                if let Some(caller) = caller {
                    include(caller);
                } else {
                    for &class in &reflected {
                        if linker.classes.file(class).is_some()
                            && owner.is_none_or(|base| linker.classes.is_assignable(class, base))
                        {
                            include(class);
                        }
                    }
                }
            }
            reflection.query(Kind::Method, Some(owners.clone()), names.clone());
            queries.push((owners, names));
        }
        reflection.expand(linker)?;
        for (index, m) in reflection.members.iter_mut().enumerate() {
            if m.kind != Kind::Method
                || m.access & (STATIC | crate::java::classfile::ABSTRACT) != 0
                || !queries.iter().any(|(owners, names)| {
                    owners.contains(&m.owner)
                        && names.as_ref().is_none_or(|set| set.contains(&m.reference.name))
                })
                || !self.scanned.insert(index)
            {
                continue;
            }
            // AOT still needs a non-virtual entry point for a compiled
            // body. Its receiver is the declaring class. The exposed
            // MethodType is constructed with the real caller at lookup.
            let handle = MethodHandle {
                kind: 7,
                interface: linker.classes.is_interface(m.owner),
                target: m.reference.clone(),
            };
            match constant_dynamic::special_entry(m.owner, &handle, linker) {
                Ok(adapter) => m.special_adapter = direct::BASE as u32 + adapter,
                Err(error) if error.is::<LinkageFailure>() || error.is::<MissingRuntimeClass>() => {
                }
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

fn prepare<R: Read + Seek>(lookup: u32, linker: &mut Linker<R>) -> Result<Vec<W<'static>>> {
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

// Keep the Lookup policy's scratch slots (9 onwards) free.
const METHOD: u32 = 5;
const FLAGS: u32 = 6;
const PARENT: u32 = 7;
const DECLARING: u32 = 8;

fn failure<R: Read + Seek>(cause: Builtin, linker: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let error = if cause == Builtin::NoSuchMethodError {
        Builtin::NoSuchMethodException
    } else {
        Builtin::IllegalAccessException
    };
    c.extend(exceptions::new_throwable(
        linker.exception(error),
        W::StructNewDefault(linker.exception(cause)),
        W::RefNull(NULL_REF),
        true,
    ));
    c.push(W::Throw(TAG));
}

pub(in crate::wasm::bytecode) fn lookup<R: Read + Seek>(
    lookup: u32,
    linker: &mut Linker<R>,
) -> Result<Body> {
    use super::super::var_handle::fields::policy;
    use crate::wasm::bytecode::reflection::MEMBER_ID;
    let mut code = prepare(lookup, linker)?;
    linker.handle_features.defined_special = true;
    let c = &mut code;
    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let superclass = virtual_call(
        Builtin::Class,
        "getSuperclass",
        "()Ljava/lang/Class;",
        linker,
    )?;
    // A non-direct superinterface cannot be named in invokespecial.
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(1),
        W::RefEq,
        W::BrIf(0),
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Class, "isInterface", "()Z", linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::Call(superclass),
        W::LocalTee(METHOD),
        W::LocalGet(1),
        W::RefEq,
        W::BrIf(1),
        W::LocalGet(METHOD),
        W::LocalSet(PARENT),
        W::Br(1),
        W::End,
        W::LocalGet(4),
        W::Call(virtual_call(
            Builtin::Class,
            "getInterfaces",
            "()[Ljava/lang/Class;",
            linker,
        )?),
        W::LocalTee(METHOD),
        cast(classes),
        W::ArrayLen,
        W::LocalSet(FLAGS),
        W::Loop(BlockType::Empty),
        W::LocalGet(FLAGS),
        W::If(BlockType::Empty),
        W::LocalGet(METHOD),
        cast(classes),
        W::LocalGet(FLAGS),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(FLAGS),
        W::ArrayGet(classes),
        W::LocalGet(1),
        W::RefEq,
        W::BrIf(2),
        W::Br(1),
        W::End,
        W::End,
    ]);
    failure(Builtin::IncompatibleClassChangeError, linker, c);
    c.extend([W::End, W::Loop(BlockType::Empty)]);
    let mut locals = vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD];
    locals.extend(policy::reference_access(lookup, DECLARING, linker, c)?);
    let kind = 5 + locals.len() as u32;
    locals.push(ValType::I32);
    // The common runtime resolver walks the hierarchy by mirror identity,
    // including the exact result type and conflicting default methods.
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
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
        W::LocalSet(METHOD),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalTee(METHOD),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
            linker.exception(Builtin::NoSuchMethodException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(METHOD),
        W::Throw(TAG),
        W::End,
    ]);
    failure(Builtin::NoSuchMethodError, linker, c);
    c.extend([
        W::End,
        W::I32Const(member::SPECIAL_METHOD),
        W::LocalSet(kind),
        W::LocalGet(METHOD),
        W::RefTestNonNull(crate::wasm::bytecode::arrays::ARRAY_HEAP),
        W::If(BlockType::Empty),
        W::I32Const(CONFLICT_FLAGS),
        W::LocalSet(FLAGS),
        W::Else,
        W::LocalGet(METHOD),
        W::Call(virtual_call(
            Builtin::Method,
            "getDeclaringClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::LocalSet(DECLARING),
        W::LocalGet(METHOD),
        W::Call(virtual_call(
            Builtin::Method,
            "getModifiers",
            "()I",
            linker,
        )?),
        W::LocalTee(FLAGS),
        W::I32Const(i32::from(STATIC)),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    failure(Builtin::IncompatibleClassChangeError, linker, c);
    c.push(W::End);
    policy::member_access(
        [FLAGS, DECLARING, DECLARING, DECLARING],
        false,
        None,
        linker,
        c,
    )?;
    c.push(W::End);
    // Resolve the symbolic declaration first. ACC_SUPER then selects the
    // implementation starting at the immediate parent, even for a grandparent.
    c.extend([
        W::LocalGet(PARENT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PARENT),
        W::LocalSet(1),
        W::RefNull(NULL_REF),
        W::LocalSet(PARENT),
        W::Br(1),
        W::End,
        W::LocalGet(FLAGS),
        W::I32Const(i32::from(crate::java::classfile::ABSTRACT)),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    failure(Builtin::AbstractMethodError, linker, c);
    c.extend([
        W::End,
        W::LocalGet(METHOD),
        W::RefTestNonNull(crate::wasm::bytecode::arrays::ARRAY_HEAP),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    // Defined methods carry their declaring mirror inline. Their IDs
    // belong to the defining image, never the archive metadata column.
    let method = linker.builtin_instance(Builtin::Method);
    field(method, crate::wasm::dynamic_class::METHOD_OWNER, METHOD, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    member::grant_access(METHOD, linker, c);
    c.extend([
        W::I32Const(member::SPECIAL_METHOD),
        W::LocalSet(kind),
        W::Else,
    ]);
    field(method, MEMBER_ID, METHOD, c);
    c.extend([
        W::Call(linker.special_adapter()),
        W::LocalTee(kind),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    failure(Builtin::IllegalAccessError, linker, c);
    c.extend([
        W::End,
        W::RefNull(NULL_REF),
        W::LocalSet(METHOD),
        W::End,
        W::End,
        W::LocalGet(3),
        W::I32Const(0),
        W::LocalGet(4),
        W::ArrayNewFixed {
            array_type_index: classes,
            array_size: 1,
        },
        W::Call(virtual_call(
            method_type::BUILTIN,
            "insertParameterTypes",
            "(I[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::LocalGet(METHOD),
        W::LocalGet(kind),
    ]);
    varargs::finish_member(FLAGS, METHOD, linker, c);
    c.extend([W::Return, W::End, W::Unreachable, W::End]);
    Ok(Body::new(locals, code))
}

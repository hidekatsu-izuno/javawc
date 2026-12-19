//! Compare a single exposed bean type or an event's type closure with a
//! requested type. Both arguments are reflection objects supplied at runtime.
use super::*;
use crate::wasm::bytecode::documents::virtual_call;
use indexmap::IndexMap;
use std::collections::BTreeSet;

const ACTUAL: u32 = 0;
const REQUIRED: u32 = 1;
const EVENT: u32 = 2;
const VALUE: u32 = 3;
const ACTUAL_ID: u32 = 4;
const REQUIRED_ID: u32 = 5;
const E: BlockType = BlockType::Empty;
use crate::wasm::bytecode::Code;

#[derive(Default)]
pub(in crate::wasm::bytecode) struct MatchingTypes {
    types: IndexMap<Type, (u32, Code)>,
    expanded: Option<(usize, BTreeSet<u32>)>,
    code: Code,
}

fn args(ty: &Type) -> &[Argument] {
    match ty {
        Type::Class { arguments, .. } => arguments,
        _ => unreachable!(),
    }
}

fn object_args(arguments: &[Argument]) -> bool {
    arguments.iter().all(|arg| matches!(arg, Argument::Exact(Type::Class { name, .. }) if name == "java/lang/Object"))
}

impl MatchingTypes {
    pub(in crate::wasm::bytecode) fn record(&mut self, ty: &Type, raw: u32, code: &[W<'static>]) {
        if matches!(ty, Type::Class { .. }) && generics::concrete(ty) {
            self.types
                .entry(ty.clone())
                .or_insert_with(|| (raw, code.to_vec()));
        }
    }

    pub(in crate::wasm::bytecode) fn expand<R: Read + Seek>(
        &mut self,
        l: &mut Linker<R>,
    ) -> Result<()> {
        let classes = l.reflected_classes();
        if self
            .expanded
            .as_ref()
            .is_some_and(|(n, old)| *n == self.types.len() && *old == classes)
        {
            return Ok(());
        }
        let equals = virtual_call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", l)?;
        let assignable = virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            l,
        )?;
        let class = l.classes.load_builtin(Builtin::Class);
        let variable = l.classes.load("java/lang/reflect/TypeVariable")?;
        let invalid = l.exception(Builtin::IllegalArgumentException);
        let c = &mut self.code;
        c.clear();
        c.extend([W::LocalGet(EVENT), W::If(E), W::LocalGet(ACTUAL)]);
        l.type_test(variable, c);
        c.push(W::If(E));
        c.extend(exceptions::throw_new(invalid));
        c.extend([W::End, W::LocalGet(ACTUAL)]);
        l.type_test(class, c);
        c.push(W::If(E));
        // Canonicalizing a raw generic class leaves unresolved parameters.
        for &raw in &classes {
            let generic = l.classes.file(raw).is_some_and(|file| {
                file.signature
                    .as_deref()
                    .is_some_and(|sig| sig.starts_with('<'))
            }) || l
                .classes
                .builtin(raw)
                .and_then(|b| {
                    crate::wasm::platform_class_signature(b.name(), l.classes.target_release())
                })
                .is_some_and(|sig| sig.starts_with('<'));
            if generic {
                c.extend([
                    W::LocalGet(ACTUAL),
                    W::Call(l.class_mirror(raw).1),
                    W::RefEq,
                    W::If(E),
                ]);
                c.extend(exceptions::throw_new(invalid));
                c.push(W::End);
            }
        }
        // Interfaces and primitives lack an Object superclass in Weld's
        // hierarchy discovery, unlike Java isAssignableFrom for interfaces.
        c.extend([
            W::LocalGet(ACTUAL),
            W::Call(virtual_call(Builtin::Class, "isPrimitive", "()Z", l)?),
            W::LocalGet(ACTUAL),
            W::Call(virtual_call(Builtin::Class, "isInterface", "()Z", l)?),
            W::LocalGet(REQUIRED),
            W::Call(l.class_mirror(OBJECT).1),
            W::RefEq,
            W::I32And,
            W::I32Or,
            W::If(E),
            W::LocalGet(ACTUAL),
            W::LocalSet(VALUE),
            W::End,
            W::End,
            W::End,
        ]);

        // A primitive bean type and its wrapper have the same resolution rules.
        for primitive in Primitive::VALUES {
            let raw = l.classes.load(primitive.wrapper())?;
            let boxed = l.class_mirror(raw).1;
            let primitive = l.primitive_mirror(primitive).1;
            for local in [ACTUAL, REQUIRED] {
                c.extend([
                    W::LocalGet(local),
                    W::Call(primitive),
                    W::RefEq,
                    W::If(E),
                    W::Call(boxed),
                    W::LocalSet(local),
                    W::End,
                ]);
            }
        }
        c.extend([
            W::LocalGet(ACTUAL),
            W::LocalGet(REQUIRED),
            W::Call(equals),
            W::If(E),
            W::I32Const(1),
            W::Return,
            W::End,
        ]);

        // Retain the JVM class fast path for class-to-class comparisons.
        c.push(W::LocalGet(ACTUAL));
        l.type_test(class, c);
        c.push(W::LocalGet(REQUIRED));
        l.type_test(class, c);
        c.extend([
            W::I32And,
            W::If(E),
            W::LocalGet(EVENT),
            W::If(E),
            W::LocalGet(VALUE),
            W::RefIsNull,
            W::LocalGet(REQUIRED),
            W::LocalGet(ACTUAL),
            W::Call(assignable),
            W::I32And,
            W::Return,
            W::End,
            W::I32Const(0),
            W::Return,
            W::End,
        ]);

        // Assign a compact ID to each known parameterization. Emit the
        // reflection constructor once, independent of the number of matches.
        for (i, (_, (_, code))) in self.types.iter().enumerate() {
            c.extend_from_slice(code);
            c.push(W::LocalSet(VALUE));
            for (local, id) in [(ACTUAL, ACTUAL_ID), (REQUIRED, REQUIRED_ID)] {
                c.extend([
                    W::LocalGet(local),
                    W::LocalGet(VALUE),
                    W::Call(equals),
                    W::If(E),
                    W::I32Const(i as i32 + 1),
                    W::LocalSet(id),
                    W::End,
                ]);
            }
        }
        for (i, (required, (parent, _))) in self.types.iter().enumerate() {
            c.extend([
                W::LocalGet(REQUIRED_ID),
                W::I32Const(i as i32 + 1),
                W::I32Eq,
                W::If(E),
            ]);
            let wanted = args(required);
            // A class such as TextHandler implements Handler<String> without
            // itself being parameterized. Only event matching walks parents.
            for &actual in &classes {
                if !l.classes.is_assignable(actual, *parent) {
                    continue;
                }
                let matches = if actual == *parent {
                    object_args(wanted)
                } else {
                    let projected = generics::arguments(actual, &[], *parent, l)?;
                    generics::matches_arguments(&projected, wanted, l)?
                };
                if matches {
                    c.extend([
                        W::LocalGet(ACTUAL),
                        W::Call(l.class_mirror(actual).1),
                        W::RefEq,
                        W::If(E),
                        if actual == *parent {
                            W::I32Const(1)
                        } else {
                            W::LocalGet(EVENT)
                        },
                        W::Return,
                        W::End,
                    ]);
                }
            }
            for (j, (actual, (raw, _))) in self.types.iter().enumerate() {
                if i == j || !l.classes.is_assignable(*raw, *parent) {
                    continue;
                }
                let projected = generics::arguments(*raw, args(actual), *parent, l)?;
                if generics::matches_arguments(&projected, wanted, l)? {
                    c.extend([
                        W::LocalGet(ACTUAL_ID),
                        W::I32Const(j as i32 + 1),
                        W::I32Eq,
                        W::If(E),
                        if raw == parent {
                            W::I32Const(1)
                        } else {
                            W::LocalGet(EVENT)
                        },
                        W::Return,
                        W::End,
                    ]);
                }
            }
            c.extend([W::I32Const(0), W::Return, W::End]);
        }
        // A raw observer can receive a parameterized event. A bean must
        // expose the requested raw type and have only Object arguments.
        c.push(W::LocalGet(REQUIRED));
        l.type_test(class, c);
        c.push(W::If(E));
        for (i, (ty, (raw, _))) in self.types.iter().enumerate() {
            let mirror = l.class_mirror(*raw).1;
            c.extend([
                W::LocalGet(ACTUAL_ID),
                W::I32Const(i as i32 + 1),
                W::I32Eq,
                W::If(E),
                W::LocalGet(EVENT),
                W::If(E),
            ]);
            if l.classes.is_interface(*raw) {
                c.extend([
                    W::LocalGet(REQUIRED),
                    W::Call(l.class_mirror(OBJECT).1),
                    W::RefEq,
                    W::If(E),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
            }
            c.extend([
                W::LocalGet(REQUIRED),
                W::Call(mirror),
                W::Call(assignable),
                W::Return,
                W::End,
            ]);
            if object_args(args(ty)) {
                c.extend([W::LocalGet(REQUIRED), W::Call(mirror), W::RefEq, W::Return]);
            }
            c.push(W::End);
        }
        c.extend([W::End, W::I32Const(0), W::End]);
        self.expanded = Some((self.types.len(), classes));
        Ok(())
    }

    pub(in crate::wasm::bytecode) fn body(&mut self) -> (Signature, Body) {
        (
            Signature {
                params: vec![Value::Ref(OBJECT), Value::Ref(OBJECT), Value::Int],
                result: Some(Value::Int),
            },
            Body::new(
                [PAYLOAD, ValType::I32, ValType::I32],
                std::mem::take(&mut self.code),
            ),
        )
    }
}

//! Elide built-in factories only when the next operation consumes the entire
//! result without retaining it. The intermediate reference has no other observer.
use super::*;
use crate::wasm::bytecode::{boxing::Method as Boxing, standard::StringMethod};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Temporary {
    Boxed(Primitive),
    Decimal { owner: u32, scaled: bool },
    CharacterString,
    CharacterStringAtZero,
    EnumValues(u32),
    EnumElement(u32, i32),
    NewArray,
    InitialElement(i32),
}

impl<R: Read + Seek> Linker<R> {
    // Keep deferred linkage and loader checks: only a direct built-in task
    // can prove the factory's behaviour and a non-null result.
    pub(in crate::wasm::bytecode) fn temporary_result(&self, function: u32) -> Option<Temporary> {
        let Task::Method(factory) = &self.queue[function as usize] else {
            return None;
        };
        if factory.name == "values" {
            let owner = self.classes.loaded(&factory.class)?;
            let builtin = self.classes.builtin(owner)?;
            // Desktop stubs throw even for values().length and values()[n].
            if matches!(builtin, Builtin::AwtDesktop(_)) {
                return None;
            }
            enums::constants(builtin, self.classes.target_release())?;
            if factory.descriptor == format!("()[L{};", builtin.name()) {
                self.classes
                    .builtin_method(owner, "values", &factory.descriptor)?;
                return Some(Temporary::EnumValues(owner));
            }
            return None;
        }
        if !matches!(factory.name.as_str(), "valueOf" | "toString") {
            return None;
        }
        let owner = self.classes.loaded(&factory.class)?;
        if factory.name == "valueOf"
            && self.classes.builtin(owner)
                == Some(Builtin::Crypto(
                    crate::wasm::bytecode::crypto::Class::BigDecimal,
                ))
        {
            let scaled = match factory.descriptor.as_str() {
                "(J)Ljava/math/BigDecimal;" => false,
                "(JI)Ljava/math/BigDecimal;" => true,
                _ => return None,
            };
            self.classes
                .builtin_method(owner, &factory.name, &factory.descriptor)?;
            return Some(Temporary::Decimal { owner, scaled });
        }
        match self
            .classes
            .builtin_method(owner, &factory.name, &factory.descriptor)?
        {
            BuiltinMethod::Boxing(Boxing::Factory(source)) => Some(Temporary::Boxed(source)),
            BuiltinMethod::String(StringMethod::ValueOf(concat::Argument::Primitive(
                Primitive::Char,
            )))
            | BuiltinMethod::Boxing(Boxing::ToString(Primitive::Char, true)) => {
                Some(Temporary::CharacterString)
            }
            _ => None,
        }
    }

    // As in enums::values, initialize the owner before reading its fields.
    // A dynamic or out-of-bounds index retains the original array and checks.
    pub(in crate::wasm::bytecode) fn consume_enum_values(
        &mut self,
        owner: u32,
        index: Option<i32>,
        code: &mut [W<'static>],
    ) {
        let builtin = self.classes.builtin(owner).unwrap();
        let names = enums::constants(builtin, self.classes.target_release()).unwrap();
        let result = if let Some(index) = index {
            let Some(name) = names.get(index as usize) else {
                return;
            };
            W::GlobalGet(self.object_constant(builtin, name).index)
        } else {
            W::I32Const(names.len() as i32)
        };
        code.fill(W::Nop);
        code[0] = W::Call(self.initialize(owner));
        *code.last_mut().unwrap() = result;
    }

    pub(in crate::wasm::bytecode) fn value_array_read(
        &self,
        function: u32,
        source: Primitive,
        string: bool,
        at_zero: bool,
    ) -> Option<bool> {
        let Task::Virtual(call) = &self.queue[function as usize] else {
            return None;
        };
        let method = self.classes.builtin_method(
            call.receiver,
            &call.method.name,
            &call.method.descriptor,
        )?;
        match (self.classes.builtin(call.receiver)?, method) {
            (
                Builtin::Wrapper(kind),
                BuiltinMethod::Boxing(Boxing::Value {
                    source: from,
                    target,
                }),
            ) if !string && !at_zero && kind == source && from == source && target == source => {
                Some(false)
            }
            (Builtin::String, BuiltinMethod::String(method)) if string => match (at_zero, method) {
                (false, StringMethod::Length) => Some(true),
                (false, StringMethod::HashCode)
                | (true, StringMethod::CharAt | StringMethod::CodePointAt) => Some(false),
                _ => None,
            },
            _ => None,
        }
    }

    pub(in crate::wasm::bytecode) fn consume_temporary(
        &mut self,
        value: Temporary,
        start: usize,
        function: u32,
        scratch: impl FnOnce(Value) -> u32,
        code: &mut Vec<W<'static>>,
    ) {
        let Task::Virtual(call) = &self.queue[function as usize] else {
            return;
        };
        let Some(method) =
            self.classes
                .builtin_method(call.receiver, &call.method.name, &call.method.descriptor)
        else {
            return;
        };
        // Retain one slot per preceding instruction for the line table.
        let end = code.len();
        if let Temporary::Decimal { owner, scaled } = value {
            if call.receiver != owner {
                return;
            }
            // Keep both argument evaluations and class initialization. Only
            // a zero scale makes the coefficient itself an exact long.
            let conversion = match (call.method.name.as_str(), call.method.descriptor.as_str()) {
                ("scale", "()I") => {
                    if scaled {
                        let slot = scratch(Value::Int);
                        vec![W::LocalSet(slot), W::Drop, W::LocalGet(slot)]
                    } else {
                        vec![W::Drop, W::I32Const(0)]
                    }
                }
                ("signum", "()I") => {
                    let slot = scratch(Value::Long);
                    let mut ops = Vec::new();
                    if scaled {
                        ops.push(W::Drop);
                    }
                    ops.extend([
                        W::LocalTee(slot),
                        W::I64Const(0),
                        W::I64GtS,
                        W::LocalGet(slot),
                        W::I64Const(0),
                        W::I64LtS,
                        W::I32Sub,
                    ]);
                    ops
                }
                ("longValue" | "longValueExact", "()J") if !scaled => vec![],
                ("intValue", "()I") if !scaled => vec![W::I32WrapI64],
                // Round the integer directly to each target precision.
                ("floatValue", "()F") if !scaled => vec![W::F32ConvertI64S],
                ("doubleValue", "()D") if !scaled => vec![W::F64ConvertI64S],
                _ => return,
            };
            code[start..].fill(W::Nop);
            code[start] = W::Call(self.initialize(owner));
            code.extend(conversion);
            return;
        }
        match (value, method) {
            (Temporary::Boxed(boxed), BuiltinMethod::Boxing(Boxing::Value { source, target }))
                if source == boxed
                    && self.classes.builtin(call.receiver) == Some(Builtin::Wrapper(boxed)) =>
            {
                code.truncate(end - 1);
                code[start..].fill(W::Nop);
                if source != target {
                    code.extend(narrow(source.descriptor()));
                }
                source.convert(target, code);
            }
            (
                Temporary::CharacterString,
                BuiltinMethod::String(method @ (StringMethod::Length | StringMethod::IsEmpty)),
            ) => {
                code[start..end - 2].fill(W::Nop);
                code[end - 2] = W::Drop;
                code[end - 1] = W::I32Const(i32::from(matches!(method, StringMethod::Length)));
            }
            (Temporary::CharacterString, BuiltinMethod::String(StringMethod::HashCode))
            | (
                Temporary::CharacterStringAtZero,
                BuiltinMethod::String(StringMethod::CharAt | StringMethod::CodePointAt),
            ) => {
                code[start..end - 2].fill(W::Nop);
                code[end - 2] = W::I32Const(0xffff);
                code[end - 1] = W::I32And;
            }
            _ => {}
        }
    }
}

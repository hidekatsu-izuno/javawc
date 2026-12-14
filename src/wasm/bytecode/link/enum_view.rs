//! A javac enum returns a defensive copy. A private call site consuming only
//! length or one side-effect-free subscript can read the source array instead.
use super::*;
use crate::wasm::bytecode::decode::{self, CallKind, Op};

impl<R: Read + Seek> Linker<R> {
    pub(in crate::wasm::bytecode) fn enum_view(&mut self, function: u32) -> Option<u32> {
        let Task::Method(factory) = &self.queue[function as usize] else {
            return None;
        };
        if factory.name != "values" || crate::wasm::split::enabled() {
            return None;
        }
        let owner = self.classes.loaded(&factory.class)?;
        let file = self.classes.file(owner)?;
        if file.access & ENUM == 0
            || self.classes.defined_identity(owner).is_some()
            || factory.descriptor != format!("()[L{};", file.name)
        {
            return None;
        }
        let method = file
            .methods
            .iter()
            .find(|m| m.name == factory.name && m.descriptor == factory.descriptor)?;
        if method.access & (STATIC | NATIVE | SYNCHRONIZED) != STATIC {
            return None;
        }
        let body = method.code.as_ref()?;
        if !body.handlers.is_empty() || body.bytes.len() != 10 {
            return None;
        }
        let instructions = decode::instructions(&file, &body.bytes).ok()?;
        let [
            (
                _,
                Op::Field {
                    field,
                    write: false,
                    is_static: true,
                    ..
                },
            ),
            (
                _,
                Op::Call {
                    method: clone,
                    kind: CallKind::Virtual,
                    interface: false,
                    ..
                },
            ),
            (
                _,
                Op::Cast {
                    class, test: false, ..
                },
            ),
            (_, Op::Return(Some(Value::Ref(_)))),
        ] = instructions.as_slice()
        else {
            return None;
        };
        if field.class != file.name
            || field.descriptor != factory.descriptor[2..]
            || clone.class != field.descriptor
            || *class != field.descriptor
            || clone.name != "clone"
            || clone.descriptor != "()Ljava/lang/Object;"
            || !file.fields.iter().any(|f| {
                f.name == field.name
                    && f.descriptor == field.descriptor
                    && f.access & (PRIVATE | STATIC | FINAL | SYNTHETIC)
                        == PRIVATE | STATIC | FINAL | SYNTHETIC
            })
        {
            return None;
        }
        Some(self.request(Task::EnumView(factory.clone())))
    }

    pub(super) fn compile_enum_view(&mut self, requested: &MethodRef) -> Result<Definition> {
        // Compile the complete method so verification, initialization, loader
        // constraints, casts and any failures keep their original positions.
        let mut result = compile_method(self, requested, true, MethodMode::Ordinary)?;
        if let Definition::Method(_, body) = &mut result
            && let Some(&clone) = self.indices.get(&Task::Array(ArrayHelper::Clone))
            && body
                .decoded()
                .is_some_and(|ops| ops.iter().any(|op| matches!(op, W::Call(i) if *i == clone)))
        {
            let borrow = self.request(Task::EnumSnapshot);
            body.redirect_call(clone, borrow);
        }
        Ok(result)
    }

    pub(super) fn enum_snapshot(&mut self) -> Definition {
        // Reentrant initialization can observe a null source. Let clone
        // report the original exception. Keep copies when threads can race.
        Definition::Method(
            ArrayHelper::Clone.signature(),
            Body::new(
                [],
                vec![
                    W::LocalGet(0),
                    W::RefIsNull,
                    W::Call(self.single_threaded_scan()),
                    W::I32Eqz,
                    W::I32Or,
                    W::If(BlockType::Result(Value::Ref(OBJECT).wasm())),
                    W::LocalGet(0),
                    W::Call(self.array_helper(ArrayHelper::Clone)),
                    W::Else,
                    W::LocalGet(0),
                    W::End,
                    W::End,
                ],
            ),
        )
    }
}

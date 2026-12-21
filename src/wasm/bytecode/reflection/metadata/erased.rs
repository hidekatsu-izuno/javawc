//! Read unparameterized types from the existing member columns. Compare
//! resolved mirror calls, never names or erased descriptors alone.
use super::{Column, Member, Operation, PAYLOAD, Table, ValType, W, call};
use crate::wasm::bytecode::{
    Body, Code,
    link::NULL_REF,
    reflection::generic::{Annotated, Query},
};
use wasm_encoder::BlockType;

#[derive(Clone, Copy)]
enum Source {
    Result,
    Parameter,
    Parameters(u32),
}

pub(in crate::wasm::bytecode) struct Erased {
    source: Source,
    wrapper: Option<(u32, u32)>,
    fallback: Code,
}

impl Erased {
    pub(in crate::wasm::bytecode) fn new(
        query: Query,
        wrapper: Option<(u32, u32)>,
        fallback: &[W<'static>],
    ) -> Option<Self> {
        use Query::{Annotated as Ann, FieldType, Formals, Parameter, Return};
        let source = match query {
            FieldType | Return | Ann(Annotated::Field | Annotated::Return) => Source::Result,
            Parameter | Ann(Annotated::Parameter) => Source::Parameter,
            Formals | Ann(Annotated::Formals) => {
                let W::ArrayNewFixed {
                    array_type_index,
                    array_size: 0,
                } = fallback.last()?
                else {
                    return None;
                };
                Source::Parameters(*array_type_index)
            }
            _ => return None,
        };
        let wrapper = if matches!(query, Ann(_)) {
            Some(wrapper?)
        } else {
            None
        };
        Some(Self {
            source,
            wrapper,
            fallback: fallback.to_vec(),
        })
    }

    pub(in crate::wasm::bytecode) fn operation(&self) -> Operation {
        match self.source {
            Source::Result => Operation::ReturnType,
            _ => Operation::ParameterTypes,
        }
    }

    fn mirror(&self, code: &[W<'static>], target: u32) -> bool {
        match (self.wrapper, code) {
            (None, [W::Call(id)]) => *id == target,
            (Some((empty, wrap)), [W::Call(id), W::Call(e), W::RefNull(heap), W::Call(w)]) => {
                *id == target && *e == empty && *heap == NULL_REF && *w == wrap
            }
            _ => false,
        }
    }

    pub(in crate::wasm::bytecode) fn matches(
        &self,
        member: &Member,
        index: u32,
        code: &[W<'static>],
    ) -> bool {
        match self.source {
            Source::Result => self.mirror(code, member.result_mirror),
            Source::Parameter => member
                .param_mirrors
                .get(index as usize)
                .is_some_and(|&id| self.mirror(code, id)),
            Source::Parameters(array) => {
                let Some((
                    W::ArrayNewFixed {
                        array_type_index,
                        array_size,
                    },
                    items,
                )) = code.split_last()
                else {
                    return false;
                };
                let width = if self.wrapper.is_some() { 4 } else { 1 };
                *array_type_index == array
                    && *array_size as usize == member.param_mirrors.len()
                    && items.len() == member.param_mirrors.len() * width
                    && items
                        .chunks_exact(width)
                        .zip(&member.param_mirrors)
                        .all(|(item, &id)| self.mirror(item, id))
            }
        }
    }

    // Only reached for declarations without a more specific query row.
    // Preserve the existing handling of runtime-defined and invalid IDs.
    pub(in crate::wasm::bytecode) fn emit(self, table: &Table, count: usize) -> Body {
        let mut code = self.fallback;
        let default = code.pop().expect("generic default");
        code.extend([
            W::LocalGet(0),
            W::I32Const(count as i32),
            W::I32GeU,
            W::If(BlockType::Empty),
            default,
            W::Return,
            W::End,
        ]);
        let mut locals = Vec::new();
        if !matches!(self.source, Source::Parameter) {
            locals.push(ValType::I32);
        }
        locals.push(PAYLOAD);
        let mut wrap = Vec::new();
        if let Some((empty, factory)) = self.wrapper {
            wrap.extend([W::Call(empty), W::RefNull(NULL_REF), W::Call(factory)]);
        }
        table.load(&mut code);
        let column = match self.source {
            Source::Result => Column::ReturnType,
            _ => Column::ParameterTypes,
        };
        table.word(
            [
                W::I32Const(table.starts[column as usize]),
                W::LocalGet(0),
                W::I32Add,
            ],
            &mut code,
        );
        match self.source {
            Source::Result => {
                code.push(call(table.mirrors_type));
                code.extend(wrap);
            }
            Source::Parameter => {
                locals.push(ValType::I32);
                code.extend([W::LocalSet(3), W::LocalGet(1)]);
                table.word([W::LocalGet(3)], &mut code);
                code.extend([
                    W::I32GeU,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                ]);
                table.parameter_mirror(3, 1, &mut code);
                code.extend(wrap);
            }
            Source::Parameters(array) => {
                locals.extend([ValType::I32, ValType::I32, ValType::I32, PAYLOAD]);
                table.parameters(array, &wrap, &mut code);
            }
        }
        code.push(W::End);
        Body::new(locals, code)
    }
}

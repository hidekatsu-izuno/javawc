//! Reduction collectors with independent state for each partial result.
use super::*;

const OP: &str = "java/util/function/BinaryOperator";
const PRESENT: u32 = 0;
const VALUE: u32 = 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Factory {
    Extreme(bool),
    Optional,
    Seeded,
    Mapped,
}

impl Factory {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let seeded = matches!(self, Self::Seeded | Self::Mapped);
        let mapped = matches!(self, Self::Mapped);
        let operator = match self {
            Self::Extreme(max) => {
                // Share BinaryOperator's comparator null check and left-biased tie handling.
                let target = linker.call(
                    0,
                    &MethodRef {
                        class: OP.into(),
                        name: if max { "maxBy" } else { "minBy" }.into(),
                        descriptor: "(Ljava/util/Comparator;)Ljava/util/function/BinaryOperator;"
                            .into(),
                    },
                    true,
                )?;
                code.extend([W::LocalGet(0), W::Call(target), W::LocalSet(0)]);
                0
            }
            Self::Optional => 0,
            Self::Seeded => 1,
            Self::Mapped => 2,
        };
        code.extend([
            W::I32Const(i32::from(seeded)),
            if seeded {
                W::LocalGet(0)
            } else {
                W::RefNull(NULL_REF)
            },
            W::StructNew(instance(ReductionSupplier, linker)),
            W::LocalGet(operator),
            W::I32Const(i32::from(mapped)),
            if mapped {
                W::LocalGet(1)
            } else {
                W::RefNull(NULL_REF)
            },
            W::StructNew(instance(ReductionAccumulator, linker)),
            W::LocalGet(operator),
            W::StructNew(instance(ReductionCombiner, linker)),
            W::I32Const(i32::from(!seeded)),
            W::StructNew(instance(ReductionFinisher, linker)),
            W::Call(empty_set(linker)?),
            W::StructNew(instance(CollectorImpl, linker)),
        ]);
        Ok(())
    }
}

pub(super) fn callback<R: Read + Seek>(
    callback: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = instance(callback, linker);
    let state = instance(ReductionState, linker);
    if callback == ReductionSupplier {
        code.extend(field(class, 0, PRESENT));
        code.extend(field(class, 0, VALUE));
        code.push(W::StructNew(state));
        return Ok(vec![]);
    }
    let combine = callback == ReductionCombiner;
    let scratch = if callback == ReductionFinisher { 2 } else { 3 };
    for local in 1..=if combine { 2 } else { 1 } {
        nonnull(local, linker, code);
        code.push(W::LocalGet(local));
        linker.checked_cast(state, scratch, code);
        code.push(W::Drop);
    }
    if callback == ReductionFinisher {
        let optional = linker.call(
            0,
            &MethodRef {
                class: "java/util/Optional".into(),
                name: "ofNullable".into(),
                descriptor: "(Ljava/lang/Object;)Ljava/util/Optional;".into(),
            },
            false,
        )?;
        code.extend(field(class, 0, 0));
        code.push(W::If(BlockType::Result(PAYLOAD)));
        code.extend(field(state, 1, VALUE));
        code.extend([W::Call(optional), W::Else]);
        code.extend(field(state, 1, VALUE));
        code.push(W::End);
        return Ok(vec![PAYLOAD]);
    }
    if combine {
        code.extend(field(state, 2, PRESENT));
        code.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Return,
            W::End,
        ]);
        code.extend(field(state, 2, VALUE));
        code.push(W::LocalSet(2));
    } else {
        code.extend(field(class, 0, 1));
        code.push(W::If(BlockType::Empty));
        code.extend(field(class, 0, 2));
        code.push(W::LocalSet(scratch));
        nonnull(scratch, linker, code);
        code.extend([
            W::LocalGet(scratch),
            W::LocalGet(2),
            W::Call(call(FUNCTION, "apply", APPLY, linker)?),
            W::LocalSet(2),
            W::End,
        ]);
    }
    // A present null is distinct from an empty reduction until Optional.ofNullable.
    code.extend(field(state, 1, PRESENT));
    code.push(W::If(BlockType::Empty));
    code.extend(field(class, 0, 0));
    code.push(W::LocalSet(scratch));
    nonnull(scratch, linker, code);
    code.push(W::LocalGet(scratch));
    code.extend(field(state, 1, VALUE));
    code.extend([
        W::LocalGet(2),
        W::Call(call(OP, "apply", APPLY_TWO, linker)?),
        W::LocalSet(2),
        W::Else,
    ]);
    code.extend(write(state, 1, PRESENT, W::I32Const(1)));
    code.push(W::End);
    code.extend(write(state, 1, VALUE, W::LocalGet(2)));
    if combine {
        code.push(W::LocalGet(1));
    }
    Ok(vec![PAYLOAD])
}

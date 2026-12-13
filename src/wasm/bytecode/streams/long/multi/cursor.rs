//! Iterator traversal pushes one upstream input at a time. Repeated hasNext
//! calls read the cached element without advancing the mapper or its callbacks.

use super::*;

const OUTPUTS: [(Class, Stage, Class); 4] = [
    (Stream, Stage::ReferenceBatch, Cursor),
    (IntStream, Stage::IntBatch, IntCursor),
    (LongStream, Stage::LongBatch, LongCursor),
    (DoubleStream, Stage::DoubleBatch, DoubleCursor),
];

fn types(output: Class) -> (Stage, Class) {
    let &(_, stage, cursor) = OUTPUTS.iter().find(|&&(ty, _, _)| ty == output).unwrap();
    (stage, cursor)
}

pub(in crate::wasm::bytecode::streams) fn create<R: Read + Seek>(
    output: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([W::LocalGet(0), W::Call(linker.stream_helper(Helper::Claim))]);
    code.extend([
        W::LocalGet(0),
        W::Call(linker.stream_helper(Helper::Batch(output))),
        W::StructNew(instance(types(output).1, linker)),
    ]);
    Ok(Vec::new())
}

pub(super) fn wrap<R: Read + Seek>(
    output: Class,
    [source, consumer, sink, wrapper]: [u32; 4],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let (stage, _) = types(output);
    let terminal = match output {
        Stream => ReferenceMultiTerminal,
        IntStream => IntMultiTerminal,
        LongStream => LongMultiTerminal,
        DoubleStream => DoubleMultiTerminal,
        _ => unreachable!(),
    };
    let stream = instance(Pipeline, linker);
    code.extend([W::StructNewDefault(stream), W::LocalSet(wrapper)]);
    code.extend(write(stream, wrapper, KIND, W::I32Const(stage as i32)));
    code.extend(write(stream, wrapper, PARENT, W::LocalGet(source)));
    code.extend(write(stream, wrapper, ARGUMENT, W::LocalGet(consumer)));
    code.extend([W::LocalGet(wrapper), cast(stream)]);
    code.extend(field(instance(terminal, linker), sink, TEST));
    code.extend([
        W::StructSet {
            struct_type_index: stream,
            field_index: STORAGE,
        },
        W::LocalGet(wrapper),
    ]);
}

pub(in crate::wasm::bytecode::streams) fn fill<R: Read + Seek>(
    stream: u32,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    const SOURCE_STAGE: u32 = 1;
    const UPSTREAM: u32 = 2;
    const CONSUMER_LOCAL: u32 = 3;
    const OP: u32 = 4;
    let mut code = field(stream, 0, PARENT).to_vec();
    code.push(W::LocalSet(SOURCE_STAGE));
    code.extend(field(stream, SOURCE_STAGE, CANCELLED));
    return_if_exhausted(&mut code);
    code.extend(field(stream, SOURCE_STAGE, PARENT));
    code.extend([
        W::LocalTee(UPSTREAM),
        W::Call(linker.stream_helper(Helper::Take)),
        W::I32Eqz,
    ]);
    return_if_exhausted(&mut code);
    code.extend(field(stream, 0, ARGUMENT));
    code.push(W::LocalSet(CONSUMER_LOCAL));
    code.extend(field(stream, SOURCE_STAGE, KIND));
    code.push(W::LocalSet(OP));
    for &mapper in MAPPERS {
        pipeline::any_stage(OP, &[mapper.stage], &mut code);
        mapper.send(
            stream,
            SOURCE_STAGE,
            UPSTREAM,
            CONSUMER_LOCAL,
            mapper.target(linker)?,
            linker,
            &mut code,
        );
        code.extend([W::I32Const(1), W::Return, W::End]);
    }
    code.push(W::Unreachable);
    Ok(code)
}

pub(in crate::wasm::bytecode::streams) fn advance<R: Read + Seek>(
    stream: u32,
    case: &impl Fn(Stage) -> [W<'static>; 4],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const BUILDER: u32 = 4;
    const INDEX: u32 = 6;
    for (output, stage, _) in OUTPUTS {
        let owner = array_builder(output);
        let builder = instance(owner, linker);
        let array = linker.classes.load(buffer::array_type(owner))?;
        code.extend(case(stage));
        code.extend(field(stream, 0, STORAGE));
        code.extend([
            W::LocalSet(BUILDER),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
        ]);
        code.extend(field(stream, 0, POSITION));
        code.push(W::LocalTee(INDEX));
        code.extend(field(builder, BUILDER, COUNT));
        code.extend([W::I32LtU, W::BrIf(1)]);
        code.extend(write(builder, BUILDER, COUNT, W::I32Const(0)));
        // If filling throws after emitting values, the attempted advance
        // consumed the first slot. A retry starts at the following slot.
        code.extend(write(stream, 0, POSITION, W::I32Const(1)));
        code.extend([
            W::LocalGet(0),
            W::Call(linker.stream_helper(Helper::FillBatch)),
            W::I32Eqz,
        ]);
        return_if_exhausted(code);
        code.extend(write(stream, 0, POSITION, W::I32Const(0)));
        code.extend([W::Br(0), W::End, W::End]);
        code.extend([
            W::LocalGet(0),
            cast(stream),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::StructSet {
                struct_type_index: stream,
                field_index: POSITION,
            },
        ]);
        code.extend(field(builder, BUILDER, ARRAY_SLOT));
        code.extend([cast(array), W::LocalGet(INDEX), W::ArrayGet(array)]);
        if output == Stream {
            code.push(W::LocalSet(2));
            pipeline::finish(stream, 2, code);
        } else {
            match output {
                IntStream => code.push(W::I64ExtendI32S),
                DoubleStream => code.push(W::I64ReinterpretF64),
                _ => {}
            }
            code.push(W::LocalSet(5));
            super::super::finish(stream, 5, code);
        }
        code.push(W::End);
    }
    Ok(())
}

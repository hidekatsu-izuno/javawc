//! Gatherer composition. The callback plan is shared, while each traversal
//! gets a pair of states and its own short-circuit flags.
use super::*;
use crate::wasm::bytecode::{Signature, Value};

pub(in crate::wasm::bytecode::streams) const PLAN_FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD, // left callbacks
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD, // right callbacks
    ValType::I32,
    ValType::I32,
    ValType::I32,
];
const LEFT_GREEDY: u32 = 8;
const RIGHT_GREEDY: u32 = 9;
const STATELESS_GREEDY: u32 = 10;
const LEFT_OPEN: u32 = 2;
const RIGHT_OPEN: u32 = 3;

// Resolve both callback sets once on the first accessor, in encounter order.
pub(in crate::wasm::bytecode::streams) fn compose<R: Read + Seek>(
    l: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let composite = instance(GatherComposite, l);
    let plan = instance(GatherPlan, l);
    let result = instance(GathererImpl, l);
    let default = l.stream_helper(Helper::GatherSingleton(GatherDefault));
    let greedy = l.classes.load_builtin(Builtin::Streams(Greedy));
    let mut c = field(composite, 0, 2).to_vec();
    const PLAN: u32 = 1;
    const CACHED: u32 = 2;
    const BOTH: u32 = 3;
    const FAST: u32 = 4;
    c.extend([
        W::LocalTee(CACHED),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(plan),
        W::LocalSet(PLAN),
    ]);
    for side in 0..2 {
        for (i, (name, descriptor)) in [
            ("initializer", INIT),
            ("integrator", INTEGRATOR),
            ("combiner", COMBINE),
            ("finisher", FINISH),
        ]
        .into_iter()
        .enumerate()
        {
            c.extend([W::LocalGet(PLAN), cast(plan)]);
            c.extend(field(composite, 0, side));
            c.extend([
                W::Call(call(Gatherer.name(), name, descriptor, l)?),
                set(plan, 4 * side + i as u32),
            ]);
        }
        c.extend([W::LocalGet(PLAN), cast(plan)]);
        c.extend(field(plan, PLAN, 4 * side + 1));
        l.type_test(greedy, &mut c);
        c.push(set(plan, LEFT_GREEDY + side));
    }
    c.extend(field(plan, PLAN, LEFT_GREEDY));
    c.extend(field(plan, PLAN, RIGHT_GREEDY));
    c.extend([W::I32And, W::LocalTee(BOTH)]);
    let defaults = |offset: u32, op: W<'static>, c: &mut Vec<W<'static>>| {
        for slot in [offset, 4 + offset] {
            c.extend(field(plan, PLAN, slot));
            c.extend([W::Call(default), W::RefEq]);
        }
        c.push(op);
    };
    defaults(0, W::I32And, &mut c);
    c.extend([W::I32And, W::LocalSet(FAST)]);
    c.extend(write(plan, PLAN, STATELESS_GREEDY, W::LocalGet(FAST)));

    // Only a stateless greedy pair can use null as the entire state.
    c.extend([
        W::LocalGet(FAST),
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(default),
        W::Else,
        W::LocalGet(PLAN),
        W::End,
    ]);
    c.extend([
        W::LocalGet(BOTH),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(PLAN),
        W::StructNew(instance(GatherGreedyStep, l)),
        W::Else,
        W::LocalGet(PLAN),
        W::StructNew(instance(GatherStep, l)),
        W::End,
    ]);
    defaults(2, W::I32Or, &mut c);
    c.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(default),
        W::Else,
        W::LocalGet(FAST),
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(l.stream_helper(Helper::GatherSingleton(GatherStateless))),
        W::Else,
        W::LocalGet(PLAN),
        W::End,
        W::End,
    ]);
    defaults(3, W::I32And, &mut c);
    c.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(default),
        W::Else,
        W::LocalGet(PLAN),
        W::End,
        W::StructNew(result),
        W::LocalSet(CACHED),
    ]);
    c.extend(write(composite, 0, 2, W::LocalGet(CACHED)));
    c.extend([W::End, W::LocalGet(CACHED), W::End]);
    Ok((
        Signature {
            params: vec![Value::Ref(composite)],
            result: Some(Value::Ref(result)),
        },
        Body::new([PAYLOAD, PAYLOAD, ValType::I32, ValType::I32], c),
    ))
}

pub(super) fn pair<R: Read + Seek>(
    join: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let plan = instance(GatherPlan, l);
    let pair = instance(GatherPair, l);
    for side in 0..2 {
        c.extend(field(plan, 0, 4 * side));
        if join {
            c.extend([
                W::Call(l.stream_helper(Helper::GatherSingleton(GatherDefault))),
                W::RefEq,
                W::If(BlockType::Result(PAYLOAD)),
                W::RefNull(NULL_REF),
                W::Else,
            ]);
            c.extend(field(plan, 0, 4 * side + 2));
            c.extend(field(pair, 1, side));
            c.extend(field(pair, 2, side));
            c.extend([
                W::Call(call(
                    "java/util/function/BinaryOperator",
                    "apply",
                    APPLY,
                    l,
                )?),
                W::End,
            ]);
        } else {
            c.push(W::Call(call(SUPPLIER, "get", OBJECT, l)?));
        }
    }
    for local in [1, 2] {
        if join {
            c.extend(field(pair, local, LEFT_OPEN));
            c.extend(field(pair, local, RIGHT_OPEN));
            c.push(W::I32And);
        } else {
            c.push(W::I32Const(1));
        }
    }
    c.push(W::StructNew(pair));
    Ok(())
}

// For a stateless greedy composition the state argument is null.
fn state(pair: u32, local: u32, side: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
    ]);
    c.extend(field(pair, local, side));
    c.push(W::End);
}

pub(super) fn chain<R: Read + Seek>(
    kind: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let plan = instance(GatherPlan, l);
    let pair = instance(GatherPair, l);
    c.extend(field(instance(kind, l), 0, 0));
    c.push(W::LocalSet(0));
    c.extend(field(plan, 0, 1));
    state(pair, 1, 0, c);
    c.extend([
        W::LocalGet(2),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(3),
        W::StructNew(instance(GatherBridge, l)),
        W::Call(call(Integrator.name(), "integrate", INTEGRATE, l)?),
        W::LocalSet(4),
    ]);
    c.extend(field(plan, 0, STATELESS_GREEDY));
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::Return,
        W::End,
        W::LocalGet(4),
    ]);
    c.extend(field(plan, 0, LEFT_GREEDY));
    c.extend([W::I32Or, W::I32Eqz, W::If(BlockType::Empty)]);
    c.extend(write(pair, 1, LEFT_OPEN, W::I32Const(0)));
    c.extend([W::I32Const(0), W::Return, W::End]);
    // The right stage may have stopped during the left callback.
    c.extend(field(plan, 0, RIGHT_GREEDY));
    c.extend(field(pair, 1, RIGHT_OPEN));
    c.push(W::I32Or);
    Ok(vec![ValType::I32])
}

pub(super) fn forward<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bridge = instance(GatherBridge, l);
    let plan = instance(GatherPlan, l);
    let pair = instance(GatherPair, l);
    const PLAN: u32 = 2;
    const STATE: u32 = 3;
    const MORE: u32 = 4;
    c.extend(field(bridge, 0, 0));
    c.push(W::LocalSet(PLAN));
    c.extend(field(bridge, 0, 1));
    c.push(W::LocalSet(STATE));
    c.extend(field(plan, PLAN, RIGHT_GREEDY));
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    c.extend(field(pair, STATE, RIGHT_OPEN));
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::End,
    ]);
    c.extend(field(plan, PLAN, 5));
    state(pair, STATE, 1, c);
    c.push(W::LocalGet(1));
    c.extend(field(bridge, 0, 2));
    c.extend([
        W::Call(call(Integrator.name(), "integrate", INTEGRATE, l)?),
        W::LocalSet(MORE),
    ]);
    c.extend(field(plan, PLAN, STATELESS_GREEDY));
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(MORE),
        W::Return,
        W::End,
        W::LocalGet(MORE),
    ]);
    c.extend(field(plan, PLAN, RIGHT_GREEDY));
    c.extend([
        W::I32Or,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    c.extend(write(pair, STATE, RIGHT_OPEN, W::I32Const(0)));
    c.push(W::I32Const(0));
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

pub(super) fn finish<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let plan = instance(GatherPlan, l);
    let pair = instance(GatherPair, l);
    let accept = call(BI_CONSUMER, "accept", ACCEPT, l)?;
    c.extend(field(plan, 0, 3));
    state(pair, 1, 0, c);
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::StructNew(instance(GatherBridge, l)),
        W::Call(accept),
    ]);
    c.extend(field(plan, 0, 7));
    state(pair, 1, 1, c);
    c.extend([W::LocalGet(2), W::Call(accept)]);
    Ok(())
}

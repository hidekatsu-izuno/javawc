//! Java 24 gatherer callbacks and sequential pull traversal.
mod builtins;
mod composition;
mod concurrent;
use super::*;
use crate::wasm::bytecode::concat;
pub(super) use composition::{PLAN_FIELDS, compose};

const INIT: &str = "()Ljava/util/function/Supplier;";
const INTEGRATOR: &str = "()Ljava/util/stream/Gatherer$Integrator;";
const COMBINE: &str = "()Ljava/util/function/BinaryOperator;";
const FINISH: &str = "()Ljava/util/function/BiConsumer;";
const INTEGRATE: &str =
    "(Ljava/lang/Object;Ljava/lang/Object;Ljava/util/stream/Gatherer$Downstream;)Z";
const APPLY: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const ACCEPT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)V";
const ONE: &str = "(Ljava/util/stream/Gatherer$Integrator;)Ljava/util/stream/Gatherer;";
const TWO: &str = "(Ljava/util/stream/Gatherer$Integrator;Ljava/util/function/BiConsumer;)Ljava/util/stream/Gatherer;";

// GatherSink owns the traversal state and a FIFO of pending output nodes.
const STATE: u32 = 0;
const STEP: u32 = 1;
const HEAD: u32 = 2;
const TAIL: u32 = 3;
const DONE: u32 = 4;
const EXHAUSTED: i32 = 1;
const REJECTING: i32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Concurrent,
    Work,
    Cancel(Class),
    AndThen,
    Access(u32),
    Pair,
    Join,
    Forward,
    Chain(Class),
    Complete,
    BuiltinFactory(Class),
    Init(Class),
    Step(Class),
    Finish(Class),
    Abstract,
    Identity,
    Default(bool),
    SinkRejecting,
    Rejecting,
    Null,
    Noop,
    Unsupported,
    Field(u32),
    Factory([Option<u32>; 4], bool),
    Gather,
    Push,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Gatherers, "mapConcurrent", "(ILjava/util/function/Function;)Ljava/util/stream/Gatherer;") => Self::Concurrent,
        (GatherConcurrent, "get", OBJECT) => Self::Init(class),
        (GatherConcurrent, "integrate", INTEGRATE) => Self::Step(class),
        (GatherConcurrent, "accept", ACCEPT) => Self::Finish(class),
        (GatherWork, "run", "()V") => Self::Work,
        (GatherCleanup, "cancelPending", "()V") => Self::Abstract,
        (GatherQueue | GatherPair, "cancelPending", "()V") => Self::Cancel(class),
        (Gatherer, "andThen", "(Ljava/util/stream/Gatherer;)Ljava/util/stream/Gatherer;") => Self::AndThen,
        (GatherComposite, "initializer", INIT) => Self::Access(0),
        (GatherComposite, "integrator", INTEGRATOR) => Self::Access(1),
        (GatherComposite, "combiner", COMBINE) => Self::Access(2),
        (GatherComposite, "finisher", FINISH) => Self::Access(3),
        (GatherPlan, "get", OBJECT) => Self::Pair,
        (GatherPlan, "apply", APPLY) => Self::Join,
        (GatherPlan, "accept", ACCEPT) => Self::Complete,
        (GatherBridge, "push", "(Ljava/lang/Object;)Z") => Self::Forward,
        (GatherStep | GatherGreedyStep, "integrate", INTEGRATE) => Self::Chain(class),
        (Gatherers, "fold", "(Ljava/util/function/Supplier;Ljava/util/function/BiFunction;)Ljava/util/stream/Gatherer;") => Self::BuiltinFactory(GatherFold),
        (Gatherers, "scan", "(Ljava/util/function/Supplier;Ljava/util/function/BiFunction;)Ljava/util/stream/Gatherer;") => Self::BuiltinFactory(GatherScan),
        (Gatherers, "windowSliding", "(I)Ljava/util/stream/Gatherer;") => Self::BuiltinFactory(GatherSliding),
        (Gatherers, "windowFixed", "(I)Ljava/util/stream/Gatherer;") => Self::BuiltinFactory(GatherFixed),
        (GatherFold | GatherScan | GatherFixed | GatherSliding, "get", OBJECT) => Self::Init(class),
        (GatherFold | GatherScan | GatherFixed | GatherSliding, "integrate", INTEGRATE) => Self::Step(class),
        (GatherFold | GatherScan | GatherFixed | GatherSliding, "accept", ACCEPT) => Self::Finish(class),
        (Stream | Pipeline, "gather", "(Ljava/util/stream/Gatherer;)Ljava/util/stream/Stream;") => Self::Gather,
        (Downstream, "push", "(Ljava/lang/Object;)Z") => Self::Abstract,
        (Downstream, "isRejecting", "()Z") => Self::Rejecting,
        (GatherSink, "isRejecting", "()Z") => Self::SinkRejecting,
        (GatherSink, "push", "(Ljava/lang/Object;)Z") => Self::Push,
        (Integrator, "integrate", INTEGRATE) => Self::Abstract,
        (Integrator, "of", "(Ljava/util/stream/Gatherer$Integrator;)Ljava/util/stream/Gatherer$Integrator;") => Self::Identity,
        (Integrator, "ofGreedy", "(Ljava/util/stream/Gatherer$Integrator$Greedy;)Ljava/util/stream/Gatherer$Integrator$Greedy;") => Self::Identity,
        (Gatherer, "integrator", INTEGRATOR) => Self::Abstract,
        (Gatherer, "initializer", INIT) => Self::Default(false),
        (Gatherer, "combiner", COMBINE) => Self::Default(false),
        (Gatherer, "finisher", FINISH) => Self::Default(false),
        (Gatherer, "defaultInitializer", INIT) => Self::Default(true),
        (Gatherer, "defaultCombiner", COMBINE) => Self::Default(true),
        (Gatherer, "defaultFinisher", FINISH) => Self::Default(true),
        (GathererImpl, "initializer", INIT) => Self::Field(0),
        (GathererImpl, "integrator", INTEGRATOR) => Self::Field(1),
        (GathererImpl, "combiner", COMBINE) => Self::Field(2),
        (GathererImpl, "finisher", FINISH) => Self::Field(3),
        (GatherDefault, "get", OBJECT) => Self::Null,
        (GatherDefault, "apply", APPLY) => Self::Unsupported,
        (GatherDefault, "accept", ACCEPT) => Self::Noop,
        (GatherStateless, "apply", APPLY) => Self::Null,
        (Gatherer, "ofSequential", ONE) => Self::Factory([None,Some(0),None,None],false),
        (Gatherer, "ofSequential", TWO) => Self::Factory([None,Some(0),None,Some(1)],false),
        (Gatherer, "ofSequential", "(Ljava/util/function/Supplier;Ljava/util/stream/Gatherer$Integrator;)Ljava/util/stream/Gatherer;") => Self::Factory([Some(0),Some(1),None,None],false),
        (Gatherer, "ofSequential", "(Ljava/util/function/Supplier;Ljava/util/stream/Gatherer$Integrator;Ljava/util/function/BiConsumer;)Ljava/util/stream/Gatherer;") => Self::Factory([Some(0),Some(1),None,Some(2)],false),
        (Gatherer, "of", ONE) => Self::Factory([None,Some(0),None,None],true),
        (Gatherer, "of", TWO) => Self::Factory([None,Some(0),None,Some(1)],true),
        (Gatherer, "of", "(Ljava/util/function/Supplier;Ljava/util/stream/Gatherer$Integrator;Ljava/util/function/BinaryOperator;Ljava/util/function/BiConsumer;)Ljava/util/stream/Gatherer;") => Self::Factory([Some(0),Some(1),Some(2),Some(3)],false),
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract => ABSTRACT,
            Self::Concurrent
            | Self::BuiltinFactory(_)
            | Self::Identity
            | Self::Default(true)
            | Self::Factory(..) => STATIC,
            _ => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Concurrent => return Ok(concurrent::factory(l, c)),
            Self::Work => return concurrent::run(l, c),
            Self::Cancel(kind) => return concurrent::cancel(kind, l, c),
            Self::Init(GatherConcurrent) => c.push(W::StructNewDefault(instance(GatherQueue, l))),
            Self::Step(GatherConcurrent) => return concurrent::flush(false, l, c),
            Self::Finish(GatherConcurrent) => return concurrent::flush(true, l, c),
            Self::AndThen => {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefNull(NULL_REF),
                    W::StructNew(instance(GatherComposite, l)),
                ]);
            }
            Self::Access(slot) => {
                c.extend([
                    W::LocalGet(0),
                    W::Call(l.stream_helper(Helper::GatherComposition)),
                    W::LocalSet(0),
                ]);
                c.extend(field(instance(GathererImpl, l), 0, slot));
            }
            Self::Pair => composition::pair(false, l, c)?,
            Self::Join => composition::pair(true, l, c)?,
            Self::Forward => return composition::forward(l, c),
            Self::Chain(kind) => return composition::chain(kind, l, c),
            Self::Complete => composition::finish(l, c)?,
            Self::BuiltinFactory(kind) => return Ok(builtins::factory(kind, l, c)),
            Self::Init(kind) => builtins::init(kind, l, c)?,
            Self::Step(kind) => return builtins::step(kind, l, c),
            Self::Finish(kind) => return builtins::finish(kind, l, c),
            Self::Abstract => c.push(W::Unreachable),
            Self::Identity => c.push(W::LocalGet(0)),
            Self::Default(_) => c.push(W::Call(
                l.stream_helper(Helper::GatherSingleton(GatherDefault)),
            )),
            Self::SinkRejecting => {
                c.extend(field(instance(GatherSink, l), 0, DONE));
                c.extend([W::I32Const(REJECTING), W::I32Eq]);
            }
            Self::Rejecting => c.push(W::I32Const(0)),
            Self::Null => c.push(W::RefNull(NULL_REF)),
            Self::Noop => (),
            Self::Unsupported => {
                let message = W::Call(concat::word("This combiner cannot be used!", l));
                exceptions::throw_new_with_message(
                    l.exception(Builtin::UnsupportedOperationException),
                    message,
                    c,
                );
            }
            Self::Field(slot) => c.extend(field(instance(GathererImpl, l), 0, slot)),
            Self::Factory(args, stateless) => {
                for arg in args.into_iter().flatten() {
                    nonnull(arg, l, c);
                }
                for (slot, arg) in args.into_iter().enumerate() {
                    let kind = if stateless && slot == 2 {
                        GatherStateless
                    } else {
                        GatherDefault
                    };
                    c.push(match arg {
                        Some(i) => W::LocalGet(i),
                        None => W::Call(l.stream_helper(Helper::GatherSingleton(kind))),
                    });
                }
                c.push(W::StructNew(instance(GathererImpl, l)));
            }
            Self::Gather => return Ok(pipeline::append(pipeline::Stage::Gather, l, c)),
            Self::Push => {
                let sink = instance(GatherSink, l);
                c.extend(field(sink, 0, DONE));
                c.extend([
                    W::I32Const(REJECTING),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                let node = instance(GatherNode, l);
                c.extend([
                    W::LocalGet(1),
                    W::RefNull(NULL_REF),
                    W::StructNew(node),
                    W::LocalSet(2),
                ]);
                c.extend(field(sink, 0, TAIL));
                c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                c.extend(write(sink, 0, HEAD, W::LocalGet(2)));
                c.push(W::Else);
                c.extend(field(sink, 0, TAIL));
                c.extend([cast(node), W::LocalGet(2), set(node, 1), W::End]);
                c.extend(write(sink, 0, TAIL, W::LocalGet(2)));
                c.push(W::I32Const(1));
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}

fn set(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}

pub(super) fn advance<R: Read + Seek>(
    stream: u32,
    value: u32,
    upstream: u32,
    sink: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use pipeline::{ARGUMENT, STORAGE};
    let ty = instance(GatherSink, l);
    let node = instance(GatherNode, l);
    // Delay user callbacks until a terminal operation requests output.
    c.extend(field(stream, 0, STORAGE));
    c.extend([W::LocalTee(sink), W::RefIsNull, W::If(BlockType::Empty)]);
    c.extend(field(stream, 0, ARGUMENT));
    c.extend([
        W::Call(call(Gatherer.name(), "initializer", INIT, l)?),
        W::Call(call(SUPPLIER, "get", OBJECT, l)?),
    ]);
    c.extend(field(stream, 0, ARGUMENT));
    c.extend([
        W::Call(call(Gatherer.name(), "integrator", INTEGRATOR, l)?),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(ty),
        W::LocalSet(sink),
    ]);
    c.extend(write(stream, 0, STORAGE, W::LocalGet(sink)));
    c.extend([W::End, W::Loop(BlockType::Empty)]);
    // Drain every result of a callback before pulling another input.
    c.extend(field(ty, sink, HEAD));
    c.extend([
        W::LocalTee(value),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(sink),
        cast(ty),
    ]);
    c.extend(field(node, value, 1));
    c.push(set(ty, HEAD));
    c.extend(field(ty, sink, HEAD));
    c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    c.extend(write(ty, sink, TAIL, W::RefNull(NULL_REF)));
    c.push(W::End);
    c.extend(field(node, value, 0));
    c.push(W::LocalSet(value));
    pipeline::finish(stream, value, c);
    c.push(W::End);
    c.extend(field(ty, sink, DONE));
    pipeline::return_if_exhausted(c);
    c.extend([
        W::LocalGet(upstream),
        W::Call(l.stream_helper(Helper::Take)),
        W::If(BlockType::Empty),
    ]);
    c.extend(field(ty, sink, STEP));
    c.extend(field(ty, sink, STATE));
    c.push(W::LocalGet(upstream));
    c.extend(pipeline::current(stream));
    c.extend([
        W::LocalGet(sink),
        W::Call(call(Integrator.name(), "integrate", INTEGRATE, l)?),
        W::BrIf(1),
        W::End,
    ]);
    // Both end of input and an integrator returning false run the finisher once.
    c.extend(write(ty, sink, DONE, W::I32Const(EXHAUSTED)));
    finish(stream, 0, sink, l, c)?;
    c.extend([W::Br(0), W::End, W::Unreachable]);
    Ok(())
}

fn finish<R: Read + Seek>(
    stream: u32,
    stage: u32,
    sink: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend(field(stream, stage, pipeline::ARGUMENT));
    c.push(W::Call(call(Gatherer.name(), "finisher", FINISH, l)?));
    c.extend(field(instance(GatherSink, l), sink, STATE));
    c.extend([
        W::LocalGet(sink),
        W::Call(call(BI_CONSUMER, "accept", ACCEPT, l)?),
    ]);
    Ok(())
}

// A short-circuiting terminal still ends the gatherer. Reject further
// emissions, but let composed finishers forward values to each other.
// Exceptional termination only cancels outstanding virtual threads.
pub(super) fn release<R: Read + Seek>(
    stream: u32,
    stage: u32,
    sink: u32,
    primary: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend(field(stream, stage, pipeline::KIND));
    c.extend([
        W::I32Const(pipeline::Stage::Gather as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    c.extend(field(stream, stage, pipeline::STORAGE));
    let ty = l.classes.load_builtin(Builtin::Streams(GatherSink));
    c.extend([
        W::LocalTee(sink),
        W::RefTestNonNull(HeapType::Concrete(ty)),
        W::If(BlockType::Empty),
    ]);
    c.extend(field(ty, sink, DONE));
    c.extend([
        W::I32Eqz,
        W::LocalGet(primary),
        W::RefIsNull,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    c.extend(write(ty, sink, DONE, W::I32Const(REJECTING)));
    finish(stream, stage, sink, l, c)?;
    c.push(W::End);
    c.extend(field(ty, sink, STATE));
    c.push(W::LocalSet(sink));
    concurrent::cleanup(sink, l, c)?;
    c.extend([W::End, W::End]);
    Ok(())
}

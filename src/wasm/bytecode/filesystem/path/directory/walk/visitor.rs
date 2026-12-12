//! FileVisitor callbacks over the same directory frames used by Files.walk.
use super::*;

const VISITOR: u32 = 3;
const WALKER: u32 = 4;
const FRAME: u32 = 5;
const PATH: u32 = 6;
const RESULT: u32 = 7;
const ERROR: u32 = 8;
const OTHER: u32 = 9;
const SKIP: u32 = 10;

fn result<R: Read + Seek>(name: &'static str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let value = linker.object_constant(Builtin::NioPath(FileVisitResult), name);
    code.extend([
        W::Call(linker.initialize(value.owner)),
        W::GlobalGet(value.index),
    ]);
}

pub(in super::super) fn default_visit<R: Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(1, linker, code);
    match name {
        "postVisitDirectory" => code.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::Throw(TAG),
            W::End,
        ]),
        "visitFileFailed" => {
            nonnull(2, linker, code);
            code.extend([W::LocalGet(2), W::Throw(TAG)]);
            return;
        }
        _ => nonnull(2, linker, code),
    }
    result("CONTINUE", linker, code);
}

pub(in super::super) fn tree<R: Read + Seek>(
    options: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if !options {
        let empty = static_method(
            Builtin::Collections(collections::Class::Collections),
            "emptySet",
            "()Ljava/util/Set;",
            linker,
        )?;
        let walk = static_method(
            Builtin::NioPath(Files),
            "walkFileTree",
            TREE_OPTIONS,
            linker,
        )?;
        code.extend([
            W::LocalGet(0),
            W::Call(empty),
            W::I32Const(i32::MAX),
            W::LocalGet(1),
            W::Call(walk),
        ]);
        return Ok(vec![]);
    }
    code.extend([
        W::LocalGet(2),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(concat::word("'maxDepth' is negative", linker)),
        code,
    );
    code.push(W::End);
    nonnull(1, linker, code);
    let iter = virtual_call(
        Builtin::Collections(collections::Class::Set),
        "iterator",
        ITERATOR,
        linker,
    )?;
    let has = virtual_call(JAVA_ITERATOR, "hasNext", HAS_NEXT, linker)?;
    let next = virtual_call(JAVA_ITERATOR, "next", NEXT, linker)?;
    let option = linker.classes.load("java/nio/file/FileVisitOption")?;
    code.extend([
        W::LocalGet(1),
        W::Call(iter),
        W::LocalSet(FRAME),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(FRAME),
        W::Call(has),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(FRAME),
        W::Call(next),
        W::LocalSet(OTHER),
    ]);
    nonnull(OTHER, linker, code);
    code.extend([
        W::LocalGet(OTHER),
        W::RefTestNonNull(HeapType::Concrete(option)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::ClassCastException, linker, code);
    code.extend([
        W::End,
        W::I32Const(1),
        W::LocalSet(SKIP),
        W::Br(0),
        W::End,
        W::End,
    ]);
    nonnull(0, linker, code);
    let walker = instance(WalkIterator, linker);
    let frame = instance(WalkFrame, linker);
    let close = internal("run", "()V", linker)?;
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::LocalGet(2),
        W::LocalGet(SKIP),
        W::I32Const(1),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(walker),
        W::LocalSet(WALKER),
        W::LocalGet(0),
        W::LocalSet(PATH),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(PATH),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    visit_entry(walker, frame, linker, code)?;
    code.extend([W::LocalGet(RESULT)]);
    result("TERMINATE", linker, code);
    code.extend([W::RefEq, W::BrIf(2), W::LocalGet(RESULT)]);
    result("SKIP_SIBLINGS", linker, code);
    code.extend([
        W::RefEq,
        W::LocalSet(SKIP),
        W::RefNull(NULL_REF),
        W::LocalSet(PATH),
        W::End,
    ]);
    field(walker, TOP, WALKER, code);
    code.extend([
        W::LocalTee(FRAME),
        W::RefIsNull,
        W::BrIf(1),
        W::RefNull(NULL_REF),
        W::LocalSet(ERROR),
        W::LocalGet(SKIP),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    // Directory iteration failures belong to postVisitDirectory.
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    field(frame, CHILDREN, FRAME, code);
    code.extend([W::Call(has), W::If(BlockType::Empty)]);
    field(frame, CHILDREN, FRAME, code);
    code.extend([W::Call(next), W::LocalSet(PATH), W::End, W::Br(2)]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(OTHER));
    rethrow_unless(OTHER, Builtin::UncheckedIOException, linker, code);
    code.extend([
        W::LocalGet(OTHER),
        W::Call(virtual_call(
            Builtin::UncheckedIOException,
            "getCause",
            "()Ljava/io/IOException;",
            linker,
        )?),
        W::LocalSet(ERROR),
        W::End,
        W::End,
        W::LocalGet(PATH),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
    ]);
    finish_frame(walker, frame, false, linker, code)?;
    code.push(W::LocalGet(VISITOR));
    field(frame, ROOT, FRAME, code);
    code.extend([
        W::LocalGet(ERROR),
        W::Call(method(FileVisitor, "postVisitDirectory", VISIT_IO, linker)?),
        W::LocalSet(RESULT),
    ]);
    nonnull(RESULT, linker, code);
    // SKIP_SIBLINGS has no effect on a completed directory.
    code.extend([W::I32Const(0), W::LocalSet(SKIP), W::LocalGet(RESULT)]);
    result("TERMINATE", linker, code);
    code.extend([W::RefEq, W::I32Eqz, W::BrIf(0), W::End, W::End, W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(ERROR),
        W::LocalGet(WALKER),
        W::Call(close),
        W::LocalGet(ERROR),
        W::Throw(TAG),
        W::End,
        W::LocalGet(WALKER),
        W::Call(close),
        W::LocalGet(0),
    ]);
    let mut locals = vec![PAYLOAD; 6];
    locals.push(ValType::I32);
    Ok(locals)
}

fn visit_entry<R: Read + Seek>(
    walker: u32,
    frame: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(walker, TOP, WALKER, code);
    code.extend([
        W::LocalSet(FRAME),
        W::RefNull(NULL_REF),
        W::LocalSet(ERROR),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(WALKER),
        W::LocalGet(PATH),
        W::Call(internal("visit", VISIT, linker)?),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(ERROR));
    rethrow_unless(ERROR, Builtin::IOException, linker, code);
    // Keep the application callbacks outside the catch for provider failures.
    code.extend([
        W::End,
        W::LocalGet(ERROR),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(VISITOR),
        W::LocalGet(PATH),
        W::LocalGet(ERROR),
        W::Call(method(FileVisitor, "visitFileFailed", VISIT_IO, linker)?),
        W::LocalSet(RESULT),
        W::Else,
    ]);
    field(walker, TOP, WALKER, code);
    code.extend([
        W::LocalTee(OTHER),
        W::LocalGet(FRAME),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(VISITOR),
        W::LocalGet(PATH),
    ]);
    field(walker, ATTRIBUTES, WALKER, code);
    code.extend([
        W::Call(method(FileVisitor, "visitFile", VISIT_OK, linker)?),
        W::LocalSet(RESULT),
        W::Else,
        W::LocalGet(OTHER),
        W::LocalSet(FRAME),
        W::LocalGet(VISITOR),
        W::LocalGet(PATH),
    ]);
    field(walker, ATTRIBUTES, WALKER, code);
    code.extend([
        W::Call(method(FileVisitor, "preVisitDirectory", VISIT_OK, linker)?),
        W::LocalTee(RESULT),
    ]);
    result("SKIP_SUBTREE", linker, code);
    code.extend([W::RefEq, W::LocalGet(RESULT)]);
    result("SKIP_SIBLINGS", linker, code);
    code.extend([W::RefEq, W::I32Or, W::If(BlockType::Empty)]);
    finish_frame(walker, frame, true, linker, code)?;
    code.extend([W::End, W::End, W::End]);
    nonnull(RESULT, linker, code);
    Ok(())
}

fn finish_frame<R: Read + Seek>(
    walker: u32,
    frame: u32,
    skip: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    pop(WALKER, FRAME, walker, frame, linker, code)?;
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.push(W::LocalSet(OTHER));
    rethrow_unless(OTHER, Builtin::IOException, linker, code);
    if !skip {
        let suppress = virtual_call(
            Builtin::Throwable,
            "addSuppressed",
            "(Ljava/lang/Throwable;)V",
            linker,
        )?;
        code.extend([
            W::LocalGet(ERROR),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(OTHER),
            W::LocalSet(ERROR),
            W::Else,
            W::LocalGet(ERROR),
            W::LocalGet(OTHER),
            W::Call(suppress),
            W::End,
        ]);
    }
    code.push(W::End);
    Ok(())
}

//! Lazy depth-first traversal through the guest filesystem provider.
pub(super) mod visitor;
use super::super::basic;
use super::list::{
    BASE_STREAM, JAVA_ITERATOR, SPLITERATORS, STREAM_SUPPORT, rethrow_unless, static_method,
    throw_unchecked,
};
use super::*;

const TOP: u32 = 0;
const DEPTH: u32 = 2;
const FOLLOW: u32 = 3;
const FILTERED: u32 = 4;
const MATCHER: u32 = 5;
const ATTRIBUTES: u32 = 6;
// Each frame owns a directory stream until it is exhausted or the walk closes.
const PARENT: u32 = 0;
const ROOT: u32 = 1;
const SOURCE: u32 = 2;
const CHILDREN: u32 = 3;
const HAS_NEXT: &str = "()Z";
const NEXT: &str = "()Ljava/lang/Object;";

fn internal<R: Read + Seek>(name: &str, descriptor: &str, linker: &mut Linker<R>) -> Result<u32> {
    let class = linked(WalkIterator, linker);
    let target = MethodRef {
        class: Builtin::NioPath(WalkIterator).name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(class, &target, false)?.0)
}

pub(super) fn open<R: Read + Seek>(
    depth: bool,
    find: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let options = 1 + u32::from(depth) + u32::from(find);
    let index = options + 1;
    let walker = options + 2;
    let item = options + 3;
    if depth {
        code.extend([
            W::LocalGet(1),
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
    }
    nonnull(options, linker, code);
    let array = linker.classes.load("[Ljava/nio/file/FileVisitOption;")?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(options),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(options),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalSet(item),
    ]);
    nonnull(item, linker, code);
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    nonnull(0, linker, code);
    let class = instance(WalkIterator, linker);
    let visit = internal("visit", VISIT, linker)?;
    let split = static_method(
        SPLITERATORS,
        "spliteratorUnknownSize",
        "(Ljava/util/Iterator;I)Ljava/util/Spliterator;",
        linker,
    )?;
    let stream = static_method(
        STREAM_SUPPORT,
        "stream",
        "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;",
        linker,
    )?;
    let on_close = virtual_call(
        BASE_STREAM,
        "onClose",
        "(Ljava/lang/Runnable;)Ljava/util/stream/BaseStream;",
        linker,
    )?;
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        if depth {
            W::LocalGet(1)
        } else {
            W::I32Const(i32::MAX)
        },
        W::LocalGet(index),
        W::I32Const(i32::from(find)),
        if find {
            W::LocalGet(2)
        } else {
            W::RefNull(NULL_REF)
        },
        W::RefNull(NULL_REF),
        W::StructNew(class),
        W::LocalTee(walker),
        W::LocalGet(0),
        W::Call(visit),
        W::LocalGet(walker),
        W::I32Const(if find { 0 } else { 17 }),
        W::Call(split),
        W::I32Const(0),
        W::Call(stream),
        W::LocalGet(walker),
        W::Call(on_close),
    ]);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

pub(super) fn visit<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linked(WalkIterator, linker);
    let frame = instance(WalkFrame, linker);
    let links = linker.classes.load("[Ljava/nio/file/LinkOption;")?;
    let nofollow = linker.object_constant(Builtin::NioPath(LinkOption), "NOFOLLOW_LINKS");
    let attrs = BasicFile(basic::Kind::Attributes);
    let attr = linked(attrs, linker);
    let mirror = linker.class_mirror(attr).1;
    let query = static_method(
        Builtin::NioPath(Files),
        "readAttributes",
        basic::QUERY,
        linker,
    )?;
    // Broken links are still entries. Retry the attribute read without following.
    code.push(W::Block(BlockType::Result(PAYLOAD)));
    field(class, FOLLOW, 0, code);
    code.push(W::If(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(1),
        W::Call(mirror),
        W::I32Const(0),
        W::ArrayNewDefault(links),
        W::Call(query),
        W::Br(3),
    ]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(2));
    rethrow_unless(2, Builtin::IOException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(1),
        W::Call(mirror),
        W::Call(linker.initialize(nofollow.owner)),
        W::GlobalGet(nofollow.index),
        W::ArrayNewFixed {
            array_type_index: links,
            array_size: 1,
        },
        W::Call(query),
        W::End,
        W::LocalTee(4),
        W::Call(method(attrs, "isDirectory", HAS_NEXT, linker)?),
    ]);
    field(class, DEPTH, 0, code);
    code.extend([
        W::LocalTee(3),
        W::I32Eqz,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    field(class, FOLLOW, 0, code);
    code.push(W::If(BlockType::Empty));
    field(class, TOP, 0, code);
    code.extend([
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(frame, ROOT, 2, code);
    let same = static_method(
        Builtin::NioPath(Files),
        "isSameFile",
        "(Ljava/nio/file/Path;Ljava/nio/file/Path;)Z",
        linker,
    )?;
    code.extend([W::LocalGet(1), W::Call(same), W::If(BlockType::Empty)]);
    let error = Builtin::IoException(io::Class::FileSystemLoop);
    let ty = linker.exception(error);
    let init = linker
        .construct(
            crate::wasm::bytecode::classes::OBJECT,
            &MethodRef {
                class: error.name().into(),
                name: "<init>".into(),
                descriptor: io::SINGLE_FILE.into(),
            },
            ty,
            ty,
        )?
        .expect("FileSystemLoopException constructor");
    code.extend([
        W::StructNewDefault(ty),
        W::LocalTee(2),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Object,
            "toString",
            NEXT_STRING,
            linker,
        )?),
        W::Call(init),
        W::LocalGet(2),
        W::Throw(TAG),
        W::End,
    ]);
    field(frame, PARENT, 2, code);
    code.extend([W::LocalSet(2), W::Br(0), W::End, W::End, W::End]);
    let open = static_method(
        Builtin::NioPath(Files),
        "newDirectoryStream",
        list::OPEN,
        linker,
    )?;
    code.extend([
        W::LocalGet(1),
        W::Call(open),
        W::LocalSet(2),
        W::LocalGet(0),
        cast(class),
    ]);
    field(class, TOP, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(2),
        W::Call(method(DirectoryStream, "iterator", ITERATOR, linker)?),
        W::StructNew(instance(DirectoryListIterator, linker)),
        W::StructNew(frame),
        W::StructSet {
            struct_type_index: class,
            field_index: TOP,
        },
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(3),
    ]);
    store(class, 0, DEPTH, W::LocalGet(3), code);
    code.push(W::End);
    store(class, 0, PENDING, W::LocalGet(1), code);
    field(class, FILTERED, 0, code);
    code.push(W::If(BlockType::Empty));
    store(class, 0, ATTRIBUTES, W::LocalGet(4), code);
    code.push(W::End);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}
const NEXT_STRING: &str = "()Ljava/lang/String;";

fn pop<R: Read + Seek>(
    walker: u32,
    current: u32,
    class: u32,
    frame: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::LocalGet(walker), cast(class)]);
    field(frame, PARENT, current, code);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: TOP,
    });
    code.extend([W::LocalGet(walker), cast(class)]);
    field(class, DEPTH, walker, code);
    code.extend([
        W::I32Const(1),
        W::I32Add,
        W::StructSet {
            struct_type_index: class,
            field_index: DEPTH,
        },
    ]);
    field(frame, SOURCE, current, code);
    code.push(W::Call(virtual_call(
        Builtin::Closeable,
        "close",
        "()V",
        linker,
    )?));
    Ok(())
}

pub(super) fn iterate<R: Read + Seek>(
    next: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linked(WalkIterator, linker);
    if next {
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(JAVA_ITERATOR, "hasNext", HAS_NEXT, linker)?),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::NoSuchElementException, linker, code);
        code.push(W::End);
        field(class, PENDING, 0, code);
        store(class, 0, PENDING, W::RefNull(NULL_REF), code);
        return Ok(vec![]);
    }
    let frame = linked(WalkFrame, linker);
    // The root is visited during open, but even its matcher must wait
    // for traversal. Clear attributes after a match so repeated hasNext
    // calls never evaluate the predicate twice for the same path.
    let test = linker
        .virtual_call(
            class,
            &MethodRef {
                class: "java/util/function/BiPredicate".into(),
                name: "test".into(),
                descriptor: "(Ljava/lang/Object;Ljava/lang/Object;)Z".into(),
            },
            true,
        )?
        .0;
    code.push(W::Loop(BlockType::Empty));
    field(class, PENDING, 0, code);
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    field(class, ATTRIBUTES, 0, code);
    code.extend([W::LocalTee(1), W::RefIsNull]);
    return_if(1, code);
    field(class, MATCHER, 0, code);
    field(class, PENDING, 0, code);
    code.extend([W::LocalGet(1), W::Call(test)]);
    store(class, 0, ATTRIBUTES, W::RefNull(NULL_REF), code);
    return_if(1, code);
    store(class, 0, PENDING, W::RefNull(NULL_REF), code);
    code.push(W::End);
    // A rejected directory still has a frame. Continue into its children.
    exceptions::open_catch(code);
    field(class, TOP, 0, code);
    code.extend([W::LocalTee(1), W::RefIsNull]);
    return_if(0, code);
    field(frame, CHILDREN, 1, code);
    code.extend([
        W::Call(virtual_call(JAVA_ITERATOR, "hasNext", HAS_NEXT, linker)?),
        W::If(BlockType::Empty),
        W::LocalGet(0),
    ]);
    field(frame, CHILDREN, 1, code);
    code.extend([
        W::Call(virtual_call(JAVA_ITERATOR, "next", NEXT, linker)?),
        W::Call(internal("visit", VISIT, linker)?),
        W::Br(3),
        W::End,
    ]);
    pop(0, 1, class, frame, linker, code)?;
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.push(W::LocalSet(1));
    rethrow_unless(1, Builtin::IOException, linker, code);
    throw_unchecked(1, linker, code)?;
    code.extend([W::End, W::Unreachable]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn close<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linked(WalkIterator, linker);
    let frame = linked(WalkFrame, linker);
    store(class, 0, ATTRIBUTES, W::RefNull(NULL_REF), code);
    store(class, 0, MATCHER, W::RefNull(NULL_REF), code);
    store(class, 0, PENDING, W::RefNull(NULL_REF), code);
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    field(class, TOP, 0, code);
    code.extend([W::LocalTee(1), W::RefIsNull, W::BrIf(1)]);
    exceptions::open_catch(code);
    pop(0, 1, class, frame, linker, code)?;
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.push(W::LocalSet(1));
    rethrow_unless(1, Builtin::IOException, linker, code);
    code.extend([W::Br(0), W::End, W::End]);
    Ok(vec![PAYLOAD])
}

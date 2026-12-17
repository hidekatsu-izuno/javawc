//! Bridge resolver calls with typed XPath values, never with interpolated XPath text.
use super::*;
use crate::wasm::bytecode::{exceptions, streams};

pub(super) const DESC: &str = "(Ljava/lang/Object;I)V";
const NO_EXT: W<'static> = W::RefNull(wasm_encoder::RefType::EXTERNREF.heap_type);

pub(super) fn evaluate<R: Read + Seek>(
    owner: Class,
    class: u32,
    mode: u32,
    context: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let compiled = l.builtin_instance(Builtin::Xpath(Compiled));
    let (expr, root, frame, receiver) = (mode + 9, mode + 10, mode + 11, mode + 12);
    let chars = l.classes.load("[C")?;
    let store = [
        W::LocalSet(mode + 4),
        W::LocalSet(mode + 3),
        W::LocalSet(mode + 2),
        W::LocalSet(mode + 1),
    ];
    let args = [
        W::LocalGet(expr),
        W::RefAsNonNull,
        W::LocalGet(root),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::LocalGet(mode),
    ];
    c.extend([
        W::LocalGet(expr),
        W::RefAsNonNull,
        W::Call(l.import(Import::XPathFrame)),
        W::LocalTee(frame),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    c.extend(args.clone());
    c.push(W::Call(l.import(Import::XPathEvaluate)));
    c.extend(store.clone());
    c.extend([W::Else, W::LocalGet(frame)]);
    if owner == JstlPath {
        // The compiler supplies typed variables only. No extension functions.
        c.extend([W::LocalGet(0), NIL, W::I32Const(1)]);
    } else {
        for slot in if owner == Compiled {
            [1, 2, 3]
        } else {
            [0, 1, 7]
        } {
            field(class, slot, 0, c);
        }
    }
    c.extend([
        W::LocalGet(context),
        NIL,
        W::StructNew(compiled),
        W::LocalSet(receiver),
    ]);
    c.extend(args);
    c.extend([
        W::LocalGet(frame),
        W::RefAsNonNull,
        W::LocalGet(receiver),
        cast(compiled),
        W::RefFunc(static_call(
            class,
            Builtin::Xpath(Compiled),
            "resolveBinding",
            DESC,
            l,
        )?),
        W::Call(l.import(Import::XPathBound)),
    ]);
    c.extend(store);
    // A variable such as $doc can supply the whole document even when
    // evaluate() received a null context. Preserve its node wrapper cache.
    field(compiled, 4, receiver, c);
    c.push(W::LocalSet(context));
    field(compiled, 5, receiver, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    field(compiled, 5, receiver, c);
    c.extend([W::Throw(exceptions::TAG), W::End, W::End]);
    Ok(())
}

const NAME: u32 = 2;
const INDEX: u32 = 3;
const ARRAY: u32 = 4;
const OBJECT: u32 = 5;
const LIST: u32 = 6;
const TEXT: u32 = 7;
const NUMBER: u32 = 8;
const KIND: u32 = 9;
const ITEM: u32 = 10;

fn frame(class: u32, c: &mut Vec<W<'static>>) {
    field(class, 0, 0, c);
    c.push(W::RefAsNonNull);
}

fn argument<R: Read + Seek>(
    class: u32,
    index: Option<i32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = l.classes.load("[C")?;
    frame(class, c);
    c.extend([W::I32Const(0), W::ArrayNewDefault(chars)]);
    if let Some(i) = index {
        c.push(W::I32Const(i));
    } else {
        c.extend([W::LocalGet(INDEX), W::I32Const(2), W::I32Add]);
    }
    c.extend([
        W::Call(l.import(Import::XPathArgument)),
        W::LocalSet(ITEM),
        W::LocalSet(KIND),
        W::LocalSet(NUMBER),
        W::LocalSet(TEXT),
        W::LocalSet(LIST),
    ]);
    if index.is_none() {
        c.extend([
            W::Block(BlockType::Result(PAYLOAD)),
            W::LocalGet(ITEM),
            W::BrOnNonNull(0),
        ]);
        for (kind, p) in [(1, Primitive::Double), (2, Primitive::Boolean)] {
            c.extend([
                W::LocalGet(KIND),
                W::I32Const(kind),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(NUMBER),
            ]);
            if kind == 2 {
                c.push(W::I32TruncSatF64S);
            }
            c.extend([
                W::Call(static_call(
                    class,
                    Builtin::Wrapper(p),
                    "valueOf",
                    &p.factory_descriptor(),
                    l,
                )?),
                W::Br(1),
                W::End,
            ]);
        }
        c.extend([
            W::LocalGet(KIND),
            W::I32Const(3),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(LIST),
        ]);
        field(class, 4, 0, c);
        c.extend([
            W::StructNew(l.builtin_instance(Builtin::Document(D::NodeListImpl))),
            W::Br(1),
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(TEXT),
        cast(chars),
        W::StructNew(l.runtime_string()),
    ]);
    if index.is_none() {
        c.push(W::End);
    }
    Ok(())
}

fn require<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    throw(Builtin::Xpath(ExpressionError), l, c);
    c.push(W::End);
}

pub(super) fn callback<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = l.classes.load("[Ljava/lang/Object;")?;
    exceptions::open_catch(c);
    argument(class, Some(0), l, c)?;
    argument(class, Some(1), l, c)?;
    c.extend([
        W::Call(concat::word("", l)),
        W::StructNew(l.builtin_instance(Builtin::Document(D::XmlQualifiedName))),
        W::LocalSet(NAME),
        W::LocalGet(1),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(class, 1, 0, c);
    require(l, c);
    field(class, 1, 0, c);
    c.extend([
        W::LocalGet(NAME),
        W::Call(virtual_call(
            Builtin::Xpath(VariableResolver),
            "resolveVariable",
            "(Ljavax/xml/namespace/QName;)Ljava/lang/Object;",
            l,
        )?),
        W::Else,
    ]);
    // JDK 25 permits application-provided XPath functions under FSP.
    if l.classes.target_release() < 25 {
        field(class, 3, 0, c);
        c.push(W::If(BlockType::Empty));
        throw(Builtin::Xpath(FunctionError), l, c);
        c.push(W::End);
    }
    field(class, 2, 0, c);
    require(l, c);
    field(class, 2, 0, c);
    c.extend([
        W::LocalGet(NAME),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Xpath(FunctionResolver),
            "resolveFunction",
            "(Ljavax/xml/namespace/QName;I)Ljavax/xml/xpath/XPathFunction;",
            l,
        )?),
        W::LocalTee(OBJECT),
    ]);
    require(l, c);
    c.extend([
        W::LocalGet(1),
        W::ArrayNewDefault(array),
        W::LocalSet(ARRAY),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(1),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ARRAY),
        cast(array),
        W::LocalGet(INDEX),
    ]);
    argument(class, None, l, c)?;
    c.extend([
        W::ArraySet(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(OBJECT),
        W::LocalGet(ARRAY),
        W::Call(static_call(
            class,
            Builtin::Streams(streams::Class::Arrays),
            "asList",
            "([Ljava/lang/Object;)Ljava/util/List;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Xpath(Function),
            "evaluate",
            "(Ljava/util/List;)Ljava/lang/Object;",
            l,
        )?),
        W::End,
        W::LocalTee(OBJECT),
    ]);
    // A null variable is unresolved. A null extension result is XPath's
    // empty value, with an empty string and false boolean conversion.
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::Xpath(ExpressionError), l, c);
    c.extend([
        W::End,
        W::Call(concat::word("", l)),
        W::LocalSet(OBJECT),
        W::End,
    ]);
    response(class, l, c)?;
    c.push(W::Return);
    exceptions::close_catch(c);
    // XPathFunctionException propagates unchanged. Unchecked resolver
    // failures cross the JAXP boundary through TransformerException.
    let runtime = l.classes.load_builtin(Builtin::RuntimeException);
    let transform = l.exception(Builtin::Document(D::TransformError));
    let string = virtual_call(Builtin::Throwable, "toString", "()Ljava/lang/String;", l)?;
    c.extend([
        W::LocalTee(OBJECT),
        W::RefTestNonNull(HeapType::Concrete(runtime)),
        W::If(BlockType::Empty),
        W::LocalGet(OBJECT),
        NIL,
        W::LocalGet(OBJECT),
        W::Call(string),
        W::I32Const(exceptions::CAUSE_LOCKED),
        NIL,
        NIL,
        W::StructNew(transform),
        W::LocalTee(OBJECT),
        W::Call(string),
        W::LocalSet(TEXT),
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::Xpath(ExpressionError)),
        W::LocalGet(OBJECT),
        W::LocalGet(TEXT),
        true,
    ));
    c.extend([
        W::LocalSet(OBJECT),
        W::End,
        W::LocalGet(0),
        cast(class),
        W::LocalGet(OBJECT),
        set(class, 5),
    ]);
    Ok(vec![
        PAYLOAD,
        I,
        PAYLOAD,
        PAYLOAD,
        EXT,
        PAYLOAD,
        ValType::F64,
        I,
        PAYLOAD,
    ])
}

fn response<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let send = l.import(Import::XPathReturn);
    let chars = l.classes.load("[C")?;
    let boolean = Builtin::Wrapper(Primitive::Boolean);
    for (kind, ty) in [(0, Builtin::String), (1, Builtin::Number), (2, boolean)] {
        let ty_id = l.classes.load_builtin(ty);
        c.extend([
            W::LocalGet(OBJECT),
            W::RefTestNonNull(HeapType::Concrete(ty_id)),
            W::If(BlockType::Empty),
        ]);
        frame(class, c);
        c.push(W::I32Const(kind));
        if kind == 0 {
            c.extend(standard::text(OBJECT, l.runtime_string(), chars));
            c.push(W::F64Const(0.0.into()));
        } else {
            c.extend([
                W::RefNull(crate::wasm::bytecode::arrays::ARRAY_HEAP),
                W::LocalGet(OBJECT),
            ]);
            if kind == 1 {
                c.push(W::Call(virtual_call(ty, "doubleValue", "()D", l)?));
            } else {
                c.extend([
                    W::Call(virtual_call(ty, "booleanValue", "()Z", l)?),
                    W::F64ConvertI32S,
                ]);
            }
        }
        c.extend([
            NO_EXT,
            W::LocalGet(OBJECT),
            W::Call(send),
            W::Return,
            W::End,
        ]);
    }
    let node = l.classes.load_builtin(Builtin::Document(D::NodeImpl));
    let list = Builtin::Document(D::NodeList);
    let list_id = l.classes.load_builtin(list);
    let start = |c: &mut Vec<W<'static>>| {
        frame(class, c);
        c.extend([
            W::I32Const(3),
            W::RefNull(crate::wasm::bytecode::arrays::ARRAY_HEAP),
            W::F64Const(0.0.into()),
        ]);
    };
    start(c);
    c.extend([
        NO_EXT,
        NIL,
        W::Call(send),
        W::LocalGet(OBJECT),
        W::RefTestNonNull(HeapType::Concrete(node)),
        W::If(BlockType::Empty),
    ]);
    start(c);
    field(class, 4, 0, c);
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(OBJECT),
        set(class, 4),
        W::End,
    ]);
    field(node, 0, OBJECT, c);
    c.extend([
        NIL,
        W::Call(send),
        W::Return,
        W::End,
        W::Call(l.class_mirror(list_id).1),
        W::LocalGet(OBJECT),
        W::Call(virtual_call(
            Builtin::Class,
            "isInstance",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::Xpath(ExpressionError), l, c);
    c.extend([
        W::End,
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(OBJECT),
        W::Call(virtual_call(list, "getLength", "()I", l)?),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(OBJECT),
        W::LocalGet(INDEX),
        W::Call(virtual_call(list, "item", "(I)Lorg/w3c/dom/Node;", l)?),
        W::LocalTee(ITEM),
        W::RefTestNonNull(HeapType::Concrete(node)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::Xpath(ExpressionError), l, c);
    c.push(W::End);
    start(c);
    field(class, 4, 0, c);
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(ITEM),
        set(class, 4),
        W::End,
    ]);
    field(node, 0, ITEM, c);
    c.extend([
        NIL,
        W::Call(send),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

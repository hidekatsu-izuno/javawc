//! Mutable SAX1 and SAX2 attributes retain Java string identity in a flat array.
use super::*;
use crate::wasm::bytecode::instant::static_call;
mod ns;
use abi::namespace as op;

const LIST: &str = "(Lorg/xml/sax/AttributeList;)V";
const ATTR: &str = "(Lorg/xml/sax/Attributes;)V";
const ADD: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
const AT: &str = "(I)Ljava/lang/String;";
const NAME: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const PAIR: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;";
const SET: &str = "(ILjava/lang/String;)V";
const LEGACY: &[&str] = &["getName", "getType", "getValue"];
const MODERN: &[&str] = &["getURI", "getLocalName", "getQName", "getType", "getValue"];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Method {
    Empty,
    LocatorCopy,
    Read(u32),
    Write(u32),
    Copy(bool),
    Length,
    At(i32),
    Find(bool, i32),
    Clear,
    Add,
    Replace,
    Update(i32),
    Remove,
    Namespace(i32),
}

impl Method {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
    (SaxNamespaceSupport,"<init>"|"reset","()V")=>Self::Namespace(0),
    (SaxNamespaceSupport,"pushContext","()V")=>Self::Namespace(op::PUSH),
    (SaxNamespaceSupport,"popContext","()V")=>Self::Namespace(op::POP),
    (SaxNamespaceSupport,"declarePrefix","(Ljava/lang/String;Ljava/lang/String;)Z")=>Self::Namespace(op::DECLARE),
    (SaxNamespaceSupport,"setNamespaceDeclUris","(Z)V")=>Self::Namespace(op::ENABLE),
    (SaxNamespaceSupport,"isNamespaceDeclUris","()Z")=>Self::Namespace(op::ENABLED),
    (SaxNamespaceSupport,"getURI",NAME)=>Self::Namespace(op::URI),
    (SaxNamespaceSupport,"getPrefix",NAME)=>Self::Namespace(op::PREFIX),
    (SaxNamespaceSupport,"getPrefixes","()Ljava/util/Enumeration;")=>Self::Namespace(op::PREFIXES),
    (SaxNamespaceSupport,"getDeclaredPrefixes","()Ljava/util/Enumeration;")=>Self::Namespace(op::DECLARED),
    (SaxNamespaceSupport,"getPrefixes","(Ljava/lang/String;)Ljava/util/Enumeration;")=>Self::Namespace(op::FILTERED),
    (SaxNamespaceSupport,"processName","(Ljava/lang/String;[Ljava/lang/String;Z)[Ljava/lang/String;")=>Self::Namespace(op::ELEMENT),
    (SaxHelperLocator|SaxHelperAttributes|SaxHelperAttributeList,"<init>","()V")=>Self::Empty,
    (SaxHelperLocator,"<init>",SET_LOCATOR)=>Self::LocatorCopy,
    (SaxHelperLocator,"getPublicId",STRING)=>Self::Read(0),
    (SaxHelperLocator,"getSystemId",STRING)=>Self::Read(1),
    (SaxHelperLocator,"getLineNumber","()I")=>Self::Read(2),
    (SaxHelperLocator,"getColumnNumber","()I")=>Self::Read(3),
    (SaxHelperLocator,"setPublicId","(Ljava/lang/String;)V")=>Self::Write(0),
    (SaxHelperLocator,"setSystemId","(Ljava/lang/String;)V")=>Self::Write(1),
    (SaxHelperLocator,"setLineNumber","(I)V")=>Self::Write(2),
    (SaxHelperLocator,"setColumnNumber","(I)V")=>Self::Write(3),
    (SaxHelperAttributes,"<init>"|"setAttributes",ATTR)=>Self::Copy(name=="<init>"),
    (SaxHelperAttributeList,"<init>"|"setAttributeList",LIST)=>Self::Copy(name=="<init>"),
    (SaxHelperAttributes|SaxHelperAttributeList,"getLength","()I")=>Self::Length,
    (SaxHelperAttributes,"getURI",AT)=>Self::At(0),
    (SaxHelperAttributes,"getLocalName",AT)=>Self::At(1),
    (SaxHelperAttributes,"getQName",AT)=>Self::At(2),
    (SaxHelperAttributeList,"getName",AT)=>Self::At(0),
    (SaxHelperAttributes|SaxHelperAttributeList,"getType"|"getValue",AT)=>Self::At(if name=="getType"{-2}else{-1}),
    (SaxHelperAttributes,"getIndex","(Ljava/lang/String;)I")=>Self::Find(false,0),
    (SaxHelperAttributes,"getIndex","(Ljava/lang/String;Ljava/lang/String;)I")=>Self::Find(true,0),
    (SaxHelperAttributes|SaxHelperAttributeList,"getType"|"getValue",NAME)=>Self::Find(false,if name=="getType"{-2}else{-1}),
    (SaxHelperAttributes,"getType"|"getValue",PAIR)=>Self::Find(true,if name=="getType"{-2}else{-1}),
    (SaxHelperAttributes|SaxHelperAttributeList,"clear","()V")=>Self::Clear,
    (SaxHelperAttributes,"addAttribute",ADD)=>Self::Add,
    (SaxHelperAttributeList,"addAttribute",ELEMENT)=>Self::Add,
    (SaxHelperAttributes,"setAttribute","(ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V")=>Self::Replace,
    (SaxHelperAttributes,"setURI",SET)=>Self::Update(0),
    (SaxHelperAttributes,"setLocalName",SET)=>Self::Update(1),
    (SaxHelperAttributes,"setQName",SET)=>Self::Update(2),
    (SaxHelperAttributes,"setType",SET)=>Self::Update(3),
    (SaxHelperAttributes,"setValue",SET)=>Self::Update(4),
    (SaxHelperAttributes,"removeAttribute","(I)V")=>Self::Remove,
    (SaxHelperAttributeList,"removeAttribute","(Ljava/lang/String;)V")=>Self::Find(false,1),
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        owner: Class,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let legacy = owner == SaxHelperAttributeList;
        let names = if legacy { LEGACY } else { MODERN };
        let width = names.len() as i32;
        let api = if legacy {
            SaxAttributeList
        } else {
            SaxAttributes
        };
        let a = l.classes.load("[Ljava/lang/Object;")?;
        let data = |c: &mut Vec<W<'static>>| {
            field(class, 0, 0, c);
            c.push(cast(a));
        };
        let len = |c: &mut Vec<W<'static>>| field(class, 1, 0, c);
        let pos = |i, slot, c: &mut Vec<W<'static>>| {
            data(c);
            offset(i, width, slot, c);
        };
        let copy = W::ArrayCopy {
            array_type_index_dst: a,
            array_type_index_src: a,
        };
        let put = |slot| W::StructSet {
            struct_type_index: class,
            field_index: slot,
        };
        let remove = |i, c: &mut Vec<W<'static>>| {
            c.extend([W::LocalGet(0), cast(class)]);
            len(c);
            c.extend([W::I32Const(1), W::I32Sub, put(1)]);
            pos(i, 0, c);
            pos(i, width, c);
            len(c);
            c.extend([
                W::LocalGet(i),
                W::I32Sub,
                W::I32Const(width),
                W::I32Mul,
                copy.clone(),
            ]);
            data(c);
            len(c);
            c.extend([
                W::I32Const(width),
                W::I32Mul,
                NO_REF,
                W::I32Const(width),
                W::ArrayFill(a),
            ]);
        };
        match self {
            Self::Empty => {}
            Self::Namespace(op) => return ns::emit(op, class, l, c),
            Self::Read(slot) => field(class, slot, 0, c),
            Self::Write(slot) => write(class, 0, slot, W::LocalGet(1), c),
            Self::LocatorCopy => {
                nonnull(1, l, c);
                for (slot, name) in [
                    "getPublicId",
                    "getSystemId",
                    "getLineNumber",
                    "getColumnNumber",
                ]
                .into_iter()
                .enumerate()
                {
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(1),
                        W::Call(call(
                            SaxLocator,
                            name,
                            if slot < 2 { STRING } else { "()I" },
                            l,
                        )?),
                        W::Call(call(
                            owner,
                            [
                                "setPublicId",
                                "setSystemId",
                                "setLineNumber",
                                "setColumnNumber",
                            ][slot],
                            if slot < 2 {
                                "(Ljava/lang/String;)V"
                            } else {
                                "(I)V"
                            },
                            l,
                        )?),
                    ]);
                }
            }
            Self::Length => len(c),
            Self::Copy(true) => c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(call(
                    owner,
                    if legacy {
                        "setAttributeList"
                    } else {
                        "setAttributes"
                    },
                    if legacy { LIST } else { ATTR },
                    l,
                )?),
            ]),
            Self::Copy(false) if legacy => {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(call(api, "getLength", "()I", l)?),
                    W::LocalSet(2),
                    W::LocalGet(0),
                    W::Call(call(owner, "clear", "()V", l)?),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(3),
                    W::LocalGet(2),
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(0),
                ]);
                for name in names {
                    c.extend([
                        W::LocalGet(1),
                        W::LocalGet(3),
                        W::Call(call(api, name, AT, l)?),
                    ]);
                }
                c.push(W::Call(call(owner, "addAttribute", ELEMENT, l)?));
                next(3, c);
                return Ok(vec![ValType::I32; 2]);
            }
            Self::Copy(false) => {
                c.extend([W::LocalGet(0), W::Call(call(owner, "clear", "()V", l)?)]);
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::Call(call(api, "getLength", "()I", l)?),
                    W::LocalTee(2),
                    put(1),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(2),
                    W::I32Const(width),
                    W::I32Mul,
                    W::ArrayNewDefault(a),
                    put(0),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(3),
                    W::LocalGet(2),
                    W::I32GeU,
                    W::BrIf(1),
                ]);
                for (slot, name) in names.iter().enumerate() {
                    pos(3, slot as i32, c);
                    c.extend([
                        W::LocalGet(1),
                        W::LocalGet(3),
                        W::Call(call(api, name, AT, l)?),
                        W::ArraySet(a),
                    ]);
                }
                next(3, c);
                return Ok(vec![ValType::I32; 2]);
            }
            Self::Clear => {
                write(class, 0, 0, NO_REF, c);
                write(class, 0, 1, W::I32Const(0), c);
            }
            Self::At(slot) => {
                c.push(W::LocalGet(1));
                len(c);
                c.extend([
                    W::I32GeU,
                    W::If(BlockType::Result(PAYLOAD)),
                    NO_REF,
                    W::Else,
                ]);
                pos(1, slot.rem_euclid(width), c);
                c.extend([W::ArrayGet(a), W::End]);
            }
            Self::Find(pair, slot) => {
                let i = if pair { 3 } else { 2 };
                c.extend([
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(i),
                ]);
                len(c);
                c.extend([W::I32GeU, W::BrIf(1)]);
                for j in 0..=u32::from(pair) {
                    pos(i, if pair { j as i32 } else { width - 3 }, c);
                    c.extend([W::ArrayGet(a), W::LocalSet(i + 1)]);
                    if legacy {
                        c.extend([
                            W::LocalGet(1),
                            W::RefIsNull,
                            W::If(BlockType::Result(ValType::I32)),
                            W::LocalGet(i + 1),
                            W::RefIsNull,
                            W::Else,
                            W::LocalGet(1),
                            W::LocalGet(i + 1),
                            W::Call(l.string_equals()),
                            W::End,
                        ]);
                    } else {
                        nonnull(i + 1, l, c);
                        c.extend([
                            W::LocalGet(i + 1),
                            W::LocalGet(j + 1),
                            W::Call(l.string_equals()),
                        ]);
                    }
                    c.push(W::If(BlockType::Empty));
                }
                match slot {
                    0 => c.push(W::LocalGet(i)),
                    1 => remove(i, c),
                    _ => {
                        pos(i, width + slot, c);
                        c.push(W::ArrayGet(a));
                    }
                }
                c.extend([W::Return, W::End]);
                if pair {
                    c.push(W::End);
                }
                next(i, c);
                if slot == 0 {
                    c.push(W::I32Const(-1));
                } else if slot < 0 {
                    c.push(NO_REF);
                }
                return Ok(vec![ValType::I32, PAYLOAD]);
            }
            Self::Add => {
                let i = width as u32 + 1;
                len(c);
                c.push(W::LocalTee(i));
                c.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(width * 5),
                    W::ArrayNewDefault(a),
                    put(0),
                    W::Else,
                ]);
                data(c);
                c.extend([
                    W::ArrayLen,
                    W::LocalTee(i + 1),
                    W::LocalGet(i),
                    W::I32Const(width),
                    W::I32Mul,
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(i + 1),
                    W::I32Const(2),
                    W::I32Mul,
                    W::ArrayNewDefault(a),
                    W::LocalTee(i + 2),
                    cast(a),
                    W::I32Const(0),
                ]);
                data(c);
                c.extend([
                    W::I32Const(0),
                    W::LocalGet(i + 1),
                    copy.clone(),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(i + 2),
                    put(0),
                    W::End,
                    W::End,
                ]);
                for slot in 0..width {
                    pos(i, slot, c);
                    c.extend([W::LocalGet(slot as u32 + 1), W::ArraySet(a)]);
                }
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(i),
                    W::I32Const(1),
                    W::I32Add,
                    put(1),
                ]);
                return Ok(vec![ValType::I32, ValType::I32, PAYLOAD]);
            }
            Self::Remove | Self::Replace | Self::Update(_) => {
                c.push(W::LocalGet(1));
                len(c);
                c.extend([
                    W::I32GeU,
                    W::If(BlockType::Empty),
                    W::Call(concat::word(
                        "Attempt to modify attribute at illegal index: ",
                        l,
                    )),
                    W::LocalGet(1),
                    W::Call(static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        "(I)Ljava/lang/String;",
                        l,
                    )?),
                ]);
                let message = match self {
                    Self::Remove => 2,
                    Self::Replace => 7,
                    _ => 3,
                };
                c.extend([W::Call(l.concatenate_strings(2)), W::LocalSet(message)]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::ArrayIndexOutOfBoundsException),
                    W::LocalGet(message),
                    c,
                );
                c.push(W::End);
                match self {
                    Self::Remove => remove(1, c),
                    Self::Update(slot) => {
                        pos(1, slot, c);
                        c.extend([W::LocalGet(2), W::ArraySet(a)]);
                    }
                    _ => {
                        for slot in 0..width {
                            pos(1, slot, c);
                            c.extend([W::LocalGet(slot as u32 + 2), W::ArraySet(a)]);
                        }
                    }
                }
                return Ok(vec![PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}
fn offset(i: u32, width: i32, slot: i32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(i),
        W::I32Const(width),
        W::I32Mul,
        W::I32Const(slot),
        W::I32Add,
    ]);
}
fn next(i: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(i),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(i),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

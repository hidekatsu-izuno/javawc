//! LoopTagSupport callbacks, page variables and the live LoopTagStatus view.
use super::{
    Class,
    Class::*,
    Op,
    emit::{cast, get, set, virtual_method},
};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        boxing::Primitive,
        collections::{self, Class as C},
        concat::word,
        documents::{nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

// TagSupport fields occupy slots 0..4.
const PAGE: u32 = 1;
const BEGIN: u32 = 4;
const END: u32 = 5;
const STEP: u32 = 6;
const VAR: u32 = 10;
const STATUS_VAR: u32 = 11;
const DEFERRED: u32 = 12;
const OLD: u32 = 13;
const STATUS: u32 = 14;
const ITEM: u32 = 15;
const INDEX: u32 = 16;
const COUNT: u32 = 17;
const LAST: u32 = 18;
const ITERATED: u32 = 19;
const OBJECT: &str = "()Ljava/lang/Object;";
const STATUS_DESC: &str = "()Ljakarta/servlet/jsp/jstl/core/LoopTagStatus;";
const DELIMS: &str = "()Ljava/lang/String;";
const LOOP: Builtin = Builtin::Servlet(JstlLoopSupport);
const JSP: Builtin = Builtin::Servlet(JspContext);
const NIL: W<'static> = W::RefNull(NULL_REF);
runtime_methods! {
    [pub(super) fn] class, name, descriptor => Op;
    (JstlLoopSupport,"<init>"|"release"|"doFinally"|"validateBegin"|"validateEnd"|"validateStep","()V") => Op::JstlLoop,
    (JstlLoopSupport,"next",OBJECT) => Op::Abstract,
    (JstlLoopSupport,"prepare","()V") => Op::Abstract,
    (JstlLoopSupport,"hasNext","()Z") => Op::Abstract,
    (JstlLoopSupport,"doStartTag"|"doAfterBody","()I") => Op::JstlLoop,
    (JstlLoopSupport,"doCatch","(Ljava/lang/Throwable;)V") => Op::JstlLoop,
    (JstlLoopSupport,"getCurrent",OBJECT) => Op::Field(ITEM),
    (JstlLoopSupport,"getLoopStatus",STATUS_DESC) => Op::JstlLoop,
    (JstlLoopSupport,"getDelims",DELIMS) => Op::JstlLoop,
    (JstlLoopSupport,"setVar","(Ljava/lang/String;)V") => Op::StoreFields {start:VAR,count:1},
    (JstlLoopSupport,"setVarStatus","(Ljava/lang/String;)V") => Op::StoreFields {start:STATUS_VAR,count:1},
    (JstlLoopStatus,"getCurrent",OBJECT) => Op::JstlLoop,
    (JstlLoopStatus,"getCount"|"getIndex","()I") => Op::JstlLoop,
    (JstlLoopStatus,"isFirst"|"isLast","()Z") => Op::JstlLoop,
    (JstlLoopStatus,"getBegin"|"getEnd"|"getStep","()Ljava/lang/Integer;") => Op::JstlLoop,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let name = method.name.as_str();
    if class == l.classes.load_builtin(Builtin::Servlet(JstlLoopStatus)) {
        return status(class, name, l, code);
    }
    let mut tag = TagCode { class, code };
    match name {
        "<init>" | "release" => {
            if name == "release" {
                let parent = MethodRef {
                    class: TagSupport.name().into(),
                    name: name.into(),
                    descriptor: "()V".into(),
                };
                tag.push([
                    W::LocalGet(0),
                    W::Call(l.special_call(class, &parent, false)?.0),
                ]);
            }
            for field in [BEGIN, END, STEP, 7, 8, 9, INDEX, COUNT, LAST] {
                tag.assign(
                    field,
                    W::I32Const(match field {
                        END => -1,
                        STEP | COUNT => 1,
                        _ => 0,
                    }),
                );
            }
            for field in [STATUS, ITEM, VAR, STATUS_VAR] {
                tag.assign(field, NIL);
            }
        }
        "validateBegin" | "validateEnd" | "validateStep" => {
            let (field, message) = match name {
                "validateBegin" => (BEGIN, "'begin' < 0"),
                "validateEnd" => (END, "'end' < 0"),
                _ => (STEP, "'step' <= 0"),
            };
            tag.read(field);
            tag.push([
                W::I32Const(i32::from(field == STEP)),
                W::I32LtS,
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(
                l.exception(Builtin::Servlet(JspTagException)),
                W::Call(word(message, l)),
                tag.code,
            );
            tag.push([W::End]);
        }
        "getDelims" => tag.push([W::Call(word(",", l))]),
        "doCatch" => {
            nonnull(1, l, tag.code);
            tag.push([W::LocalGet(1), W::Throw(exceptions::TAG)]);
        }
        "getLoopStatus" => {
            let view = l.builtin_instance(Builtin::Servlet(JstlLoopStatus));
            tag.read(STATUS);
            tag.push([W::RefIsNull, W::If(BlockType::Empty)]);
            tag.assign(STATUS, W::StructNewDefault(view));
            tag.read(STATUS);
            tag.push([cast(view), W::LocalGet(0), set(view, 0), W::End]);
            tag.read(STATUS);
        }
        "doFinally" => {
            tag.expose(None, l)?;
            return Ok(vec![PAYLOAD]);
        }
        "doStartTag" | "doAfterBody" => {
            tag.advance(name == "doStartTag", l)?;
            return Ok(vec![
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn status<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let owner = l.classes.load_builtin(LOOP);
    c.extend(get(class, 0, 0));
    c.push(W::LocalSet(1));
    match name {
        "getIndex" => {
            c.extend(get(owner, BEGIN, 1));
            c.extend(get(owner, INDEX, 1));
            c.push(W::I32Add);
        }
        "getCurrent" => c.extend([
            W::LocalGet(1),
            W::Call(virtual_method(
                class,
                JstlLoopSupport,
                "getCurrent",
                OBJECT,
                l,
            )?),
        ]),
        "getCount" => c.extend(get(owner, COUNT, 1)),
        "isFirst" => {
            c.extend(get(owner, INDEX, 1));
            c.push(W::I32Eqz);
        }
        "isLast" => c.extend(get(owner, LAST, 1)),
        _ => {
            let field = match name {
                "getBegin" => BEGIN,
                "getEnd" => END,
                "getStep" => STEP,
                _ => unreachable!(),
            };
            c.extend(get(owner, field + 3, 1));
            c.push(W::If(BlockType::Result(PAYLOAD)));
            c.extend(get(owner, field, 1));
            c.extend([
                W::Call(static_call(
                    class,
                    Builtin::Wrapper(Primitive::Int),
                    "valueOf",
                    "(I)Ljava/lang/Integer;",
                    l,
                )?),
                W::Else,
                NIL,
                W::End,
            ]);
        }
    }
    Ok(vec![PAYLOAD])
}

struct TagCode<'a> {
    class: u32,
    code: &'a mut Vec<W<'static>>,
}
impl TagCode<'_> {
    fn push(&mut self, ops: impl IntoIterator<Item = W<'static>>) {
        self.code.extend(ops)
    }
    fn read(&mut self, field: u32) {
        self.push(get(self.class, field, 0))
    }
    fn receiver(&mut self) {
        self.push([W::LocalGet(0), cast(self.class)])
    }
    fn assign(&mut self, field: u32, value: W<'static>) {
        self.receiver();
        self.push([value, set(self.class, field)])
    }
    fn add(&mut self, field: u32, n: i32) {
        self.receiver();
        self.read(field);
        self.push([W::I32Const(n), W::I32Add, set(self.class, field)]);
    }
    fn absolute_index(&mut self) {
        self.read(BEGIN);
        self.read(INDEX);
        self.push([W::I32Add]);
    }
    fn at_end(&mut self) {
        self.read(END);
        self.push([W::I32Const(-1), W::I32Ne]);
        self.absolute_index();
        self.read(END);
        self.push([W::I32GeS, W::I32And]);
    }
    fn advance<R: Read + Seek>(&mut self, start: bool, l: &mut Linker<R>) -> Result<()> {
        let class = self.class;
        let has = virtual_method(class, JstlLoopSupport, "hasNext", "()Z", l)?;
        let next = virtual_method(class, JstlLoopSupport, "next", OBJECT, l)?;
        if start {
            self.read(END);
            self.push([W::I32Const(-1), W::I32Ne]);
            self.read(BEGIN);
            self.read(END);
            self.push([
                W::I32GtS,
                W::I32And,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            self.assign(INDEX, W::I32Const(0));
            self.assign(COUNT, W::I32Const(1));
            self.assign(LAST, W::I32Const(0));
            self.assign(ITERATED, NIL);
            self.assign(DEFERRED, NIL);
            self.push([
                W::LocalGet(0),
                W::Call(virtual_method(class, JstlLoopSupport, "prepare", "()V", l)?),
            ]);
            self.read(BEGIN);
            self.discard(false, has, next);
        } else {
            self.receiver();
            self.read(INDEX);
            self.read(STEP);
            self.push([W::I32Const(1), W::I32Sub, W::I32Add, set(class, INDEX)]);
            self.add(COUNT, 1);
        }
        self.push([W::LocalGet(0), W::Call(has), W::I32Eqz]);
        if !start {
            self.at_end();
            self.push([W::I32Or]);
        }
        self.push([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
        if !start {
            self.add(INDEX, 1);
        }
        self.receiver();
        self.push([W::LocalGet(0), W::Call(next), set(class, ITEM)]);
        self.read(STEP);
        self.push([W::I32Const(1), W::I32Sub]);
        self.discard(true, has, next);
        self.expose(Some(start), l)?;
        self.receiver();
        self.push([W::LocalGet(0), W::Call(has), W::I32Eqz]);
        self.at_end();
        self.push([W::I32Or]);
        self.read(END);
        self.push([W::I32Const(-1), W::I32Ne]);
        self.absolute_index();
        self.read(STEP);
        self.push([W::I32Add]);
        self.read(END);
        self.push([
            W::I32GtS,
            W::I32And,
            W::I32Or,
            set(class, LAST),
            W::I32Const(if start { 1 } else { 2 }),
        ]);
        Ok(())
    }
    // Begin discards happen before the subset. Step discards temporarily
    // advance index so that user callbacks observe the skipped positions.
    fn discard(&mut self, subset: bool, has: u32, next: u32) {
        self.push([W::LocalSet(1)]);
        if subset {
            self.read(INDEX);
            self.push([W::LocalSet(2)]);
        }
        self.push([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(1),
            W::I32Const(0),
            W::I32LeS,
            W::BrIf(1),
        ]);
        if subset {
            self.at_end();
            self.push([W::BrIf(1)]);
        }
        self.push([W::LocalGet(0), W::Call(has), W::I32Eqz, W::BrIf(1)]);
        if subset {
            self.add(INDEX, 1);
        }
        self.push([
            W::LocalGet(0),
            W::Call(next),
            W::Drop,
            W::LocalGet(1),
            W::I32Const(1),
            W::I32Sub,
            W::LocalSet(1),
            W::Br(0),
            W::End,
            W::End,
        ]);
        if subset {
            self.assign(INDEX, W::LocalGet(2));
        }
    }

    fn expose<R: Read + Seek>(&mut self, start: Option<bool>, l: &mut Linker<R>) -> Result<()> {
        let class = self.class;
        let remove = virtual_call(JSP, "removeAttribute", "(Ljava/lang/String;I)V", l)?;
        let bind = virtual_call(
            Builtin::Servlet(ElVariableMapper),
            "setVariable",
            "(Ljava/lang/String;Ljakarta/el/ValueExpression;)Ljakarta/el/ValueExpression;",
            l,
        )?;
        let mapper = virtual_call(
            Builtin::Servlet(ElContext),
            "getVariableMapper",
            "()Ljakarta/el/VariableMapper;",
            l,
        )?;
        let context = virtual_call(JSP, "getELContext", "()Ljakarta/el/ELContext;", l)?;
        for (field, method, desc) in [
            (VAR, "getCurrent", OBJECT),
            (STATUS_VAR, "getLoopStatus", STATUS_DESC),
        ] {
            self.read(field);
            self.push([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
            if let Some(first) = start {
                let value = virtual_method(class, JstlLoopSupport, method, desc, l)?;
                self.push([
                    W::LocalGet(0),
                    W::Call(value),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                self.read(PAGE);
                self.read(field);
                self.push([W::I32Const(1), W::Call(remove), W::Else]);
                if field == VAR {
                    self.read(DEFERRED);
                    self.push([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                    self.read(PAGE);
                    self.push([
                        W::Call(context),
                        W::Call(mapper),
                        W::LocalTee(3),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    self.var_expression(context, l)?;
                    if first {
                        self.receiver();
                    }
                    self.push([W::LocalGet(3)]);
                    self.read(VAR);
                    self.push([
                        W::LocalGet(5),
                        W::Call(bind),
                        if first { set(class, OLD) } else { W::Drop },
                        W::End,
                        W::Else,
                    ]);
                }
                self.read(PAGE);
                self.read(field);
                self.push([
                    W::LocalGet(0),
                    W::Call(value),
                    W::Call(virtual_call(
                        JSP,
                        "setAttribute",
                        "(Ljava/lang/String;Ljava/lang/Object;)V",
                        l,
                    )?),
                    W::End,
                ]);
                if field == VAR {
                    self.push([W::End]);
                }
            } else {
                self.read(PAGE);
                self.read(field);
                self.push([W::I32Const(1), W::Call(remove)]);
                if field == VAR {
                    self.read(PAGE);
                    self.push([
                        W::Call(context),
                        W::Call(mapper),
                        W::LocalTee(1),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    self.push([W::LocalGet(1)]);
                    self.read(VAR);
                    self.read(OLD);
                    self.push([W::Call(bind), W::Drop, W::End]);
                }
            }
            self.push([W::End]);
        }
        Ok(())
    }

    // Array/list entries are writable by index. Other sources share one
    // IteratedExpression per tag invocation to retain iterator state.
    fn var_expression<R: Read + Seek>(&mut self, context: u32, l: &mut Linker<R>) -> Result<()> {
        let class = self.class;
        self.read(DEFERRED);
        self.read(PAGE);
        self.push([
            W::Call(context),
            W::Call(virtual_call(
                Builtin::Servlet(ElValueExpression),
                "getValue",
                "(Ljakarta/el/ELContext;)Ljava/lang/Object;",
                l,
            )?),
            W::LocalTee(4),
            W::RefIsNull,
            W::If(BlockType::Empty),
            NIL,
            W::LocalSet(5),
            W::Else,
            W::LocalGet(4),
            W::Call(virtual_call(
                Builtin::Object,
                "getClass",
                "()Ljava/lang/Class;",
                l,
            )?),
            W::Call(virtual_call(Builtin::Class, "isArray", "()Z", l)?),
            W::LocalGet(4),
        ]);
        let list = l.classes.load_builtin(Builtin::Collections(C::List));
        l.type_test(list, self.code);
        self.push([W::I32Or, W::If(BlockType::Empty)]);
        let (indexed, init) = collections::constructor(
            class,
            Builtin::Servlet(IndexedValueExpression),
            "(Ljakarta/el/ValueExpression;I)V",
            l,
        )?;
        self.push([W::StructNewDefault(indexed), W::LocalTee(5)]);
        self.read(DEFERRED);
        self.absolute_index();
        self.push([W::Call(init), W::Else, W::Block(BlockType::Empty)]);
        for ty in [
            Builtin::Collections(C::Collection),
            Builtin::Collections(C::Iterator),
            Builtin::Collections(C::Enumeration),
            Builtin::Collections(C::Map),
            Builtin::String,
        ] {
            self.push([W::LocalGet(4)]);
            let id = l.classes.load_builtin(ty);
            l.type_test(id, self.code);
            self.push([W::BrIf(0)]);
        }
        exceptions::throw_new_with_message(
            l.exception(Builtin::Servlet(ElException)),
            W::Call(word(
                "Don't know how to iterate over supplied items in forEach",
                l,
            )),
            self.code,
        );
        self.push([W::End]);
        self.read(ITERATED);
        let (iter, init) = collections::constructor(
            class,
            Builtin::Servlet(IteratedExpression),
            "(Ljakarta/el/ValueExpression;Ljava/lang/String;)V",
            l,
        )?;
        self.push([
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::StructNewDefault(iter),
            W::LocalTee(6),
        ]);
        self.read(DEFERRED);
        self.push([
            W::LocalGet(0),
            W::Call(virtual_method(
                class,
                JstlLoopSupport,
                "getDelims",
                DELIMS,
                l,
            )?),
            W::Call(init),
        ]);
        self.assign(ITERATED, W::LocalGet(6));
        let (value, init) = collections::constructor(
            class,
            Builtin::Servlet(IteratedValueExpression),
            "(Ljakarta/servlet/jsp/jstl/core/IteratedExpression;I)V",
            l,
        )?;
        self.push([W::End, W::StructNewDefault(value), W::LocalTee(5)]);
        self.read(ITERATED);
        self.absolute_index();
        self.push([W::Call(init), W::End, W::End]);
        Ok(())
    }
}

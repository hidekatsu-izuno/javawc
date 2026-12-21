//! Recursive-descent parser for Jakarta EL 6.0 expressions and templates.
use super::{dynamic::*, *};
use crate::wasm::bytecode::{boxing::Primitive, concat::word};

const PARSER: Builtin = Builtin::Servlet(ElParser);
const CHARACTER: Builtin = Builtin::Wrapper(Primitive::Char);
const STR: Builtin = Builtin::String;
const SB: Builtin = Builtin::StringBuilder;
const NODE_DESC: &str = "()Ljavawc/internal/ElNode;";
const ARGS_DESC: &str = "()Ljava/util/ArrayList;";

// ElParser fields: 0=src, 1=pos, 2=len, 3=fnMapper, 4=varMapper, 5=hasDynamic, 6=ternaryDepth
const F_SRC: u32 = 0;
const F_POS: u32 = 1;
const F_LEN: u32 = 2;
const F_FN: u32 = 3;
const F_VAR: u32 = 4;
const F_DYN: u32 = 5;
const F_TERN: u32 = 6;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Action {
    SkipWs,
    Peek,
    MatchKw,
    Match2,
    Match1Not,
    ReadIdent,
    ParseTemplate,
    ParseArgs,
    ParseExpr,
    ParseAssign,
    ParseTernary,
    ParseOr,
    ParseAnd,
    ParseEq,
    ParseRel,
    ParseConcat,
    ParseAdd,
    ParseMul,
    ParseUnary,
    ParsePostfix,
    ParsePrimary,
    ParseParen,
    ParseString,
    ParseNumber,
    ParseList,
    ParseBrace,
}

fn throw_el<R: Read + Seek>(msg: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    exceptions::throw_new_with_message(
        l.exception(Builtin::Servlet(ElException)),
        W::Call(word(msg, l)),
        c,
    );
}

fn new_list<R: Read + Seek>(
    class: u32,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(class, Builtin::Collections(C::ArrayList), "()V", l)?;
    c.extend([W::StructNewDefault(ty), W::LocalTee(slot), W::Call(init)]);
    Ok(())
}

fn new_sb<R: Read + Seek>(
    class: u32,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(class, SB, "()V", l)?;
    c.extend([W::StructNewDefault(ty), W::LocalTee(slot), W::Call(init)]);
    Ok(())
}

fn call_parser<R: Read + Seek>(
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(W::Call(virtual_call(PARSER, name, desc, l)?));
    Ok(())
}

fn call_self<R: Read + Seek>(
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(W::LocalGet(0));
    call_parser(name, desc, l, c)
}

fn match_kw<R: Read + Seek>(kw: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([W::LocalGet(0), W::Call(word(kw, l))]);
    call_parser("matchKw", "(Ljava/lang/String;)Z", l, c)
}

fn match2<R: Read + Seek>(
    c0: i32,
    c1: i32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([W::LocalGet(0), W::I32Const(c0), W::I32Const(c1)]);
    call_parser("match2", "(II)Z", l, c)
}

fn match1_not<R: Read + Seek>(
    c0: i32,
    not_next: i32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([W::LocalGet(0), W::I32Const(c0), W::I32Const(not_next)]);
    call_parser("match1Not", "(II)Z", l, c)
}

fn inc_pos(class: u32, delta: i32, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(0), cast(class)]);
    c.extend(get(class, F_POS, 0));
    c.extend([W::I32Const(delta), W::I32Add, set(class, F_POS)]);
}

enum OpMatch {
    Two(i32, i32),
    OneNot(i32, i32),
    Kw(&'static str),
}

fn emit_binary_level<R: Read + Seek>(
    next_method: &str,
    ops: &[(i32, &[OpMatch])],
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // 0: this; locals: 1: left (PAYLOAD), 2: right (PAYLOAD), 3: op (I32)
    let node_ty = l.builtin_instance(Builtin::Servlet(ElNode));
    call_self(next_method, NODE_DESC, l, c)?;
    c.extend([
        W::LocalSet(1),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::I32Const(-1),
        W::LocalSet(3),
    ]);
    // Matchers consume input. After a symbolic spelling matches, leave
    // any following keyword for the right operand.
    for (node_kind, matchers) in ops {
        for m in *matchers {
            c.extend([W::LocalGet(3), W::I32Const(0), W::I32LtS, W::If(BlockType::Empty)]);
            match *m {
                OpMatch::Two(a, b) => match2(a, b, l, c)?,
                OpMatch::OneNot(a, b) => match1_not(a, b, l, c)?,
                OpMatch::Kw(kw) => match_kw(kw, l, c)?,
            }
            c.extend([
                W::If(BlockType::Empty),
                W::I32Const(*node_kind),
                W::LocalSet(3),
                W::End,
                W::End,
            ]);
        }
    }
    c.extend([
        W::LocalGet(3),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
    ]);
    call_self(next_method, NODE_DESC, l, c)?;
    c.extend([
        W::LocalSet(2),
        W::LocalGet(3),
        W::LocalGet(1),
        W::LocalGet(2),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(node_ty),
        W::LocalSet(1),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

impl Action {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use self::Action::*;
        let char_at = virtual_call(STR, "charAt", "(I)C", l)?;
        let node_ty = l.builtin_instance(Builtin::Servlet(ElNode));
        match self {
            SkipWs => {
                // locals: 1=pos, 2=len, 3=ch
                c.extend(get(class, F_POS, 0));
                c.push(W::LocalSet(1));
                c.extend(get(class, F_LEN, 0));
                c.extend([
                    W::LocalSet(2),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::I32GeS,
                    W::BrIf(1),
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(1),
                    W::Call(char_at),
                    W::LocalTee(3),
                    W::I32Const(32), // ' '
                    W::I32Eq,
                    W::LocalGet(3),
                    W::I32Const(9), // '\t'
                    W::I32Eq,
                    W::I32Or,
                    W::LocalGet(3),
                    W::I32Const(10), // '\n'
                    W::I32Eq,
                    W::I32Or,
                    W::LocalGet(3),
                    W::I32Const(13), // '\r'
                    W::I32Eq,
                    W::I32Or,
                    W::I32Eqz,
                    W::BrIf(1),
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(1),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    set(class, F_POS),
                ]);
                return Ok(vec![ValType::I32; 3]);
            }
            Peek => {
                // local 1=pos
                call_self("skipWs", "()V", l, c)?;
                c.extend(get(class, F_POS, 0));
                c.push(W::LocalTee(1));
                c.extend(get(class, F_LEN, 0));
                c.extend([
                    W::I32GeS,
                    W::If(BlockType::Empty),
                    W::I32Const(-1),
                    W::Return,
                    W::End,
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([W::LocalGet(1), W::Call(char_at)]);
                return Ok(vec![ValType::I32]);
            }
            MatchKw => {
                // 0: this, 1: kw; locals: 2=pos, 3=end
                call_self("skipWs", "()V", l, c)?;
                c.extend(get(class, F_POS, 0));
                c.push(W::LocalSet(2));
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(STR, "startsWith", "(Ljava/lang/String;I)Z", l)?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(virtual_call(STR, "length", "()I", l)?),
                    W::I32Add,
                    W::LocalTee(3),
                ]);
                c.extend(get(class, F_LEN, 0));
                c.extend([W::I32LtS, W::If(BlockType::Empty)]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(3),
                    W::Call(virtual_call(STR, "codePointAt", "(I)I", l)?),
                    W::Call(static_call(
                        class,
                        CHARACTER,
                        "isJavaIdentifierPart",
                        "(I)Z",
                        l,
                    )?),
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::End,
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(3),
                    set(class, F_POS),
                    W::I32Const(1),
                ]);
                return Ok(vec![ValType::I32; 2]);
            }
            Match2 => {
                // 0: this, 1: c0, 2: c1; local 3=pos
                call_self("skipWs", "()V", l, c)?;
                c.extend(get(class, F_POS, 0));
                c.extend([W::LocalTee(3), W::I32Const(1), W::I32Add]);
                c.extend(get(class, F_LEN, 0));
                c.extend([
                    W::I32GeS,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(3),
                    W::Call(char_at),
                    W::LocalGet(1),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(3),
                    W::I32Const(1),
                    W::I32Add,
                    W::Call(char_at),
                    W::LocalGet(2),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(3),
                    W::I32Const(2),
                    W::I32Add,
                    set(class, F_POS),
                    W::I32Const(1),
                ]);
                return Ok(vec![ValType::I32]);
            }
            Match1Not => {
                // 0: this, 1: c0, 2: notNext; local 3=pos
                call_self("skipWs", "()V", l, c)?;
                c.extend(get(class, F_POS, 0));
                c.push(W::LocalTee(3));
                c.extend(get(class, F_LEN, 0));
                c.extend([
                    W::I32GeS,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(3),
                    W::Call(char_at),
                    W::LocalGet(1),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::LocalGet(2),
                    W::I32Const(0),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::I32Const(1),
                    W::I32Add,
                ]);
                c.extend(get(class, F_LEN, 0));
                c.extend([W::I32LtS, W::If(BlockType::Empty)]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(3),
                    W::I32Const(1),
                    W::I32Add,
                    W::Call(char_at),
                    W::LocalGet(2),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::End,
                    W::End,
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(3),
                    W::I32Const(1),
                    W::I32Add,
                    set(class, F_POS),
                    W::I32Const(1),
                ]);
                return Ok(vec![ValType::I32]);
            }
            ReadIdent => {
                // Locals 1..3 are UTF-16 offsets, 4 is the current code point.
                let point = virtual_call(STR, "codePointAt", "(I)I", l)?;
                let width = static_call(class, CHARACTER, "charCount", "(I)I", l)?;
                call_self("skipWs", "()V", l, c)?;
                c.extend(get(class, F_POS, 0));
                c.extend([W::LocalTee(1), W::LocalSet(2)]);
                c.extend(get(class, F_LEN, 0));
                c.extend([
                    W::LocalTee(3),
                    W::LocalGet(2),
                    W::I32LeS,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(2),
                    W::Call(point),
                    W::LocalTee(4),
                    W::Call(static_call(
                        class,
                        CHARACTER,
                        "isJavaIdentifierStart",
                        "(I)Z",
                        l,
                    )?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                    W::LocalGet(2),
                    W::LocalGet(4),
                    W::Call(width),
                    W::I32Add,
                    W::LocalSet(2),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::I32GeS,
                    W::BrIf(1),
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(2),
                    W::Call(point),
                    W::LocalTee(4),
                    W::Call(static_call(
                        class,
                        CHARACTER,
                        "isJavaIdentifierPart",
                        "(I)Z",
                        l,
                    )?),
                    W::I32Eqz,
                    W::BrIf(1),
                    W::LocalGet(2),
                    W::LocalGet(4),
                    W::Call(width),
                    W::I32Add,
                    W::LocalSet(2),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(2),
                    set(class, F_POS),
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(STR, "substring", "(II)Ljava/lang/String;", l)?),
                ]);
                return Ok(vec![ValType::I32; 4]);
            }
            ParseTemplate => {
                // 0: this, 1: allowComposite; locals: 2=parts, 3=sb, 4=pos, 5=len, 6=ch, 7=expr
                let list_add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
                let sb_append_c = virtual_call(SB, "append", "(C)Ljava/lang/StringBuilder;", l)?;
                let sb_len = virtual_call(SB, "length", "()I", l)?;
                let sb_str = virtual_call(SB, "toString", "()Ljava/lang/String;", l)?;
                new_list(class, 2, l, c)?;
                new_sb(class, 3, l, c)?;
                c.extend(get(class, F_LEN, 0));
                c.extend([
                    W::LocalSet(5),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(4),
                    W::LocalGet(5),
                    W::I32GeS,
                    W::BrIf(1),
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(4),
                    W::Call(char_at),
                    W::LocalTee(6),
                    // Check escape \${ or \#{
                    W::I32Const(92), // '\\'
                    W::I32Eq,
                    W::LocalGet(4),
                    W::I32Const(2),
                    W::I32Add,
                    W::LocalGet(5),
                    W::I32LtS,
                    W::I32And,
                    W::If(BlockType::Empty),
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(4),
                    W::I32Const(1),
                    W::I32Add,
                    W::Call(char_at),
                    W::LocalTee(6),
                    W::I32Const(36), // '$'
                    W::I32Eq,
                    W::LocalGet(6),
                    W::I32Const(35), // '#'
                    W::I32Eq,
                    W::I32Or,
                    W::If(BlockType::Empty),
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(4),
                    W::I32Const(2),
                    W::I32Add,
                    W::Call(char_at),
                    W::I32Const(123), // '{'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::LocalGet(6),
                    W::Call(sb_append_c),
                    W::I32Const(123),
                    W::Call(sb_append_c),
                    W::Drop,
                    W::LocalGet(4),
                    W::I32Const(3),
                    W::I32Add,
                    W::LocalSet(4),
                    W::Br(3),
                    W::End,
                    W::End,
                    // Restore ch = '\\'
                    W::I32Const(92),
                    W::LocalSet(6),
                    W::End,
                    // Check ${ or #{
                    W::LocalGet(6),
                    W::I32Const(36),
                    W::I32Eq,
                    W::LocalGet(6),
                    W::I32Const(35),
                    W::I32Eq,
                    W::I32Or,
                    W::LocalGet(4),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalGet(5),
                    W::I32LtS,
                    W::I32And,
                    W::If(BlockType::Empty),
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(4),
                    W::I32Const(1),
                    W::I32Add,
                    W::Call(char_at),
                    W::I32Const(123), // '{'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::Call(sb_len),
                    W::I32Const(0),
                    W::I32GtS,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::I32Const(NODE_LITERAL),
                    W::LocalGet(3),
                    W::Call(sb_str),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Call(list_add),
                    W::Drop,
                ]);
                new_sb(class, 3, l, c)?;
                c.extend([
                    W::End,
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(1),
                    set(class, F_DYN),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(4),
                    W::I32Const(2),
                    W::I32Add,
                    set(class, F_POS),
                ]);
                call_self("parseExpr", NODE_DESC, l, c)?;
                c.push(W::LocalSet(7));
                call_self("skipWs", "()V", l, c)?;
                c.extend(get(class, F_POS, 0));
                c.extend([
                    W::LocalTee(4),
                    W::LocalGet(5),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                ]);
                throw_el("Unclosed EL expression", l, c);
                c.push(W::End);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(4),
                    W::Call(char_at),
                    W::I32Const(125), // '}'
                    W::I32Ne,
                    W::If(BlockType::Empty),
                ]);
                throw_el("Expected '}' to close EL expression", l, c);
                c.extend([
                    W::End,
                    W::LocalGet(4),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(4),
                    W::LocalGet(2),
                    W::LocalGet(7),
                    W::Call(list_add),
                    W::Drop,
                    W::Br(2),
                    W::End,
                    W::End,
                    // Literal character
                    W::LocalGet(3),
                    W::LocalGet(6),
                    W::Call(sb_append_c),
                    W::Drop,
                    W::LocalGet(4),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(4),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                // After scan
                c.extend(get(class, F_DYN, 0));
                c.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(NODE_LITERAL),
                    W::LocalGet(3),
                    W::Call(sb_str),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                    W::LocalGet(3),
                    W::Call(sb_len),
                    W::I32Const(0),
                    W::I32GtS,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::I32Const(NODE_LITERAL),
                    W::LocalGet(3),
                    W::Call(sb_str),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Call(list_add),
                    W::Drop,
                    W::End,
                    W::LocalGet(2),
                    W::Call(virtual_call(LIST, "size", "()I", l)?),
                    W::I32Const(1),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::I32Const(0),
                    W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                throw_el("Composite expression not allowed in MethodExpression", l, c);
                c.extend([
                    W::End,
                    W::I32Const(NODE_COMPOSITE),
                    W::LocalGet(2),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                ]);
                return Ok(vec![
                    PAYLOAD,
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                    PAYLOAD,
                ]);
            }
            ParseArgs => {
                // locals: 1=args (PAYLOAD), 2=ch (I32)
                let list_add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
                new_list(class, 1, l, c)?;
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::I32Const(41), // ')'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                c.extend([
                    W::LocalGet(1),
                    W::Return,
                    W::End,
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(1),
                ]);
                call_self("parseAssign", NODE_DESC, l, c)?;
                c.extend([W::Call(list_add), W::Drop]);
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::LocalTee(2),
                    W::I32Const(44), // ','
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                c.extend([
                    W::Br(1),
                    W::End,
                    W::LocalGet(2),
                    W::I32Const(41), // ')'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                c.extend([W::Br(2), W::End]);
                throw_el("Expected ',' or ')' in argument list", l, c);
                c.extend([W::End, W::End, W::LocalGet(1)]);
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            ParseExpr => {
                // Semicolon operator (left-associative)
                return emit_binary_level(
                    "parseAssign",
                    &[(NODE_SEMI, &[OpMatch::OneNot(59, -1)])],
                    l,
                    c,
                );
            }
            ParseAssign => {
                // locals: 1=saved (I32), 2=id (PAYLOAD), 3=left (PAYLOAD), 4=right (PAYLOAD), 5=params (PAYLOAD)
                let eq = virtual_call(STR, "equals", "(Ljava/lang/Object;)Z", l)?;
                let list_add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
                call_self("skipWs", "()V", l, c)?;
                c.extend(get(class, F_POS, 0));
                c.push(W::LocalSet(1));
                call_self("readIdent", "()Ljava/lang/String;", l, c)?;
                c.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                // Reject keywords as single lambda parameter name
                for (i, kw) in ["true", "false", "null", "not", "empty"].iter().enumerate() {
                    c.extend([W::LocalGet(2), W::Call(word(kw, l)), W::Call(eq)]);
                    if i > 0 {
                        c.push(W::I32Or);
                    }
                }
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                match2(45, 62, l, c)?; // "->"
                c.push(W::If(BlockType::Empty));
                new_list(class, 5, l, c)?;
                c.extend([W::LocalGet(5), W::LocalGet(2), W::Call(list_add), W::Drop]);
                call_self("parseAssign", NODE_DESC, l, c)?;
                c.extend([
                    W::LocalSet(4),
                    W::I32Const(NODE_LAMBDA),
                    W::LocalGet(5),
                    W::LocalGet(4),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                    W::End,
                    W::End,
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    set(class, F_POS),
                ]);
                call_self("parseTernary", NODE_DESC, l, c)?;
                c.push(W::LocalSet(3));
                match1_not(61, 61, l, c)?; // '=' not '=='
                c.push(W::If(BlockType::Empty));
                call_self("parseAssign", NODE_DESC, l, c)?;
                c.extend([
                    W::LocalSet(4),
                    W::I32Const(NODE_ASSIGN),
                    W::LocalGet(3),
                    W::LocalGet(4),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                    W::LocalGet(3),
                ]);
                return Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD]);
            }
            ParseTernary => {
                // locals: 1=cond, 2=then_n, 3=else_n
                call_self("parseOr", NODE_DESC, l, c)?;
                c.push(W::LocalSet(1));
                match1_not(63, -1, l, c)?; // '?'
                c.extend([
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(class),
                ]);
                c.extend(get(class, F_TERN, 0));
                c.extend([W::I32Const(1), W::I32Add, set(class, F_TERN)]);
                call_self("parseAssign", NODE_DESC, l, c)?;
                c.extend([W::LocalSet(2), W::LocalGet(0), cast(class)]);
                c.extend(get(class, F_TERN, 0));
                c.extend([W::I32Const(1), W::I32Sub, set(class, F_TERN)]);
                match1_not(58, -1, l, c)?; // ':'
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                throw_el("Expected ':' in conditional expression", l, c);
                c.push(W::End);
                call_self("parseAssign", NODE_DESC, l, c)?;
                c.extend([
                    W::LocalSet(3),
                    W::I32Const(NODE_TERNARY),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD; 3]);
            }
            ParseOr => {
                return emit_binary_level(
                    "parseAnd",
                    &[(NODE_OR, &[OpMatch::Two(124, 124), OpMatch::Kw("or")])],
                    l,
                    c,
                );
            }
            ParseAnd => {
                return emit_binary_level(
                    "parseEq",
                    &[(NODE_AND, &[OpMatch::Two(38, 38), OpMatch::Kw("and")])],
                    l,
                    c,
                );
            }
            ParseEq => {
                return emit_binary_level(
                    "parseRel",
                    &[
                        (NODE_EQ, &[OpMatch::Two(61, 61), OpMatch::Kw("eq")]),
                        (NODE_NE, &[OpMatch::Two(33, 61), OpMatch::Kw("ne")]),
                    ],
                    l,
                    c,
                );
            }
            ParseRel => {
                return emit_binary_level(
                    "parseConcat",
                    &[
                        (NODE_LE, &[OpMatch::Two(60, 61), OpMatch::Kw("le")]),
                        (NODE_GE, &[OpMatch::Two(62, 61), OpMatch::Kw("ge")]),
                        (NODE_LT, &[OpMatch::OneNot(60, 61), OpMatch::Kw("lt")]),
                        (NODE_GT, &[OpMatch::OneNot(62, 61), OpMatch::Kw("gt")]),
                    ],
                    l,
                    c,
                );
            }
            ParseConcat => {
                return emit_binary_level(
                    "parseAdd",
                    &[(NODE_CONCAT, &[OpMatch::Two(43, 61)])],
                    l,
                    c,
                );
            }
            ParseAdd => {
                return emit_binary_level(
                    "parseMul",
                    &[
                        (NODE_ADD, &[OpMatch::OneNot(43, 61)]),
                        (NODE_SUB, &[OpMatch::OneNot(45, 62)]),
                    ],
                    l,
                    c,
                );
            }
            ParseMul => {
                return emit_binary_level(
                    "parseUnary",
                    &[
                        (NODE_MUL, &[OpMatch::OneNot(42, -1)]),
                        (NODE_DIV, &[OpMatch::OneNot(47, -1), OpMatch::Kw("div")]),
                        (NODE_MOD, &[OpMatch::OneNot(37, -1), OpMatch::Kw("mod")]),
                    ],
                    l,
                    c,
                );
            }
            ParseUnary => {
                // local 1=operand
                match1_not(45, 62, l, c)?; // '-' not '->'
                c.push(W::If(BlockType::Empty));
                call_self("parseUnary", NODE_DESC, l, c)?;
                c.extend([
                    W::LocalSet(1),
                    W::I32Const(NODE_NEG),
                    W::LocalGet(1),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                ]);
                match1_not(33, 61, l, c)?; // '!' not '!='
                c.extend([
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(1),
                    W::Else,
                ]);
                match_kw("not", l, c)?;
                c.extend([W::End, W::If(BlockType::Empty)]);
                call_self("parseUnary", NODE_DESC, l, c)?;
                c.extend([
                    W::LocalSet(1),
                    W::I32Const(NODE_NOT),
                    W::LocalGet(1),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                ]);
                match_kw("empty", l, c)?;
                c.push(W::If(BlockType::Empty));
                call_self("parseUnary", NODE_DESC, l, c)?;
                c.extend([
                    W::LocalSet(1),
                    W::I32Const(NODE_EMPTY),
                    W::LocalGet(1),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                ]);
                call_self("parsePostfix", NODE_DESC, l, c)?;
                return Ok(vec![PAYLOAD]);
            }
            ParsePostfix => {
                // locals: 1=node (PAYLOAD), 2=ch (I32), 3=prop (PAYLOAD), 4=args (PAYLOAD)
                call_self("parsePrimary", NODE_DESC, l, c)?;
                c.extend([
                    W::LocalSet(1),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                ]);
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::LocalTee(2),
                    W::I32Const(46), // '.'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                call_self("readIdent", "()Ljava/lang/String;", l, c)?;
                c.extend([
                    W::LocalTee(3),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                throw_el("Expected identifier after '.'", l, c);
                c.extend([
                    W::End,
                    W::I32Const(NODE_LITERAL),
                    W::LocalGet(3),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::LocalSet(3),
                ]);
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::I32Const(40), // '('
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                call_self("parseArgs", ARGS_DESC, l, c)?;
                c.extend([
                    W::LocalSet(4),
                    W::I32Const(NODE_METHOD_CALL),
                    W::LocalGet(1),
                    W::LocalGet(3),
                    W::LocalGet(4),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::LocalSet(1),
                    W::Else,
                    W::I32Const(NODE_PROPERTY),
                    W::LocalGet(1),
                    W::LocalGet(3),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::LocalSet(1),
                    W::End,
                    W::Br(1),
                    W::End,
                    W::LocalGet(2),
                    W::I32Const(91), // '['
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                call_self("parseExpr", NODE_DESC, l, c)?;
                c.push(W::LocalSet(3));
                match1_not(93, -1, l, c)?; // ']'
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                throw_el("Expected ']'", l, c);
                c.push(W::End);
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::I32Const(40), // '('
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                call_self("parseArgs", ARGS_DESC, l, c)?;
                c.extend([
                    W::LocalSet(4),
                    W::I32Const(NODE_METHOD_CALL),
                    W::LocalGet(1),
                    W::LocalGet(3),
                    W::LocalGet(4),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::LocalSet(1),
                    W::Else,
                    W::I32Const(NODE_PROPERTY),
                    W::LocalGet(1),
                    W::LocalGet(3),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::LocalSet(1),
                    W::End,
                    W::Br(1),
                    W::End,
                    W::LocalGet(2),
                    W::I32Const(40), // '('
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                call_self("parseArgs", ARGS_DESC, l, c)?;
                c.extend([
                    W::LocalSet(4),
                    W::I32Const(NODE_CALL),
                    W::LocalGet(1),
                    W::LocalGet(4),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::LocalSet(1),
                    W::Br(1),
                    W::End,
                    W::Br(1),
                    W::End,
                    W::End,
                    W::LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD]);
            }
            ParsePrimary => {
                // locals: 1=ch (I32), 2=id (PAYLOAD), 3=saved (I32), 4=fnName (PAYLOAD), 5=member (PAYLOAD), 6=args (PAYLOAD)
                let eq = virtual_call(STR, "equals", "(Ljava/lang/Object;)Z", l)?;
                let bool_val = static_call(
                    class,
                    Builtin::Wrapper(Primitive::Boolean),
                    "valueOf",
                    "(Z)Ljava/lang/Boolean;",
                    l,
                )?;
                let resolve_fn = virtual_call(
                    Builtin::Servlet(ElFunctionMapper),
                    "resolveFunction",
                    "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/reflect/Method;",
                    l,
                )?;
                let resolve_var = virtual_call(
                    Builtin::Servlet(ElVariableMapper),
                    "resolveVariable",
                    "(Ljava/lang/String;)Ljakarta/el/ValueExpression;",
                    l,
                )?;
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::LocalTee(1),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                throw_el("Unexpected end of expression", l, c);
                c.extend([
                    W::End,
                    W::LocalGet(1),
                    W::I32Const(40), // '('
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                call_self("parseParen", NODE_DESC, l, c)?;
                c.extend([
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::I32Const(39), // '\''
                    W::I32Eq,
                    W::LocalGet(1),
                    W::I32Const(34), // '"'
                    W::I32Eq,
                    W::I32Or,
                    W::If(BlockType::Empty),
                ]);
                call_self("parseString", NODE_DESC, l, c)?;
                c.extend([
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::I32Const(91), // '['
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                call_self("parseList", NODE_DESC, l, c)?;
                c.extend([
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::I32Const(123), // '{'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                call_self("parseBrace", NODE_DESC, l, c)?;
                c.extend([
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::I32Const(48), // '0'
                    W::I32Sub,
                    W::I32Const(9),
                    W::I32LeU,
                    W::If(BlockType::Empty),
                ]);
                call_self("parseNumber", NODE_DESC, l, c)?;
                c.extend([W::Return, W::End]);
                call_self("readIdent", "()Ljava/lang/String;", l, c)?;
                c.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                throw_el("Unexpected token in EL expression", l, c);
                c.extend([
                    W::End,
                    // true / false / null
                    W::LocalGet(2),
                    W::Call(word("true", l)),
                    W::Call(eq),
                    W::If(BlockType::Empty),
                    W::I32Const(NODE_LITERAL),
                    W::I32Const(1),
                    W::Call(bool_val),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                    W::LocalGet(2),
                    W::Call(word("false", l)),
                    W::Call(eq),
                    W::If(BlockType::Empty),
                    W::I32Const(NODE_LITERAL),
                    W::I32Const(0),
                    W::Call(bool_val),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                    W::LocalGet(2),
                    W::Call(word("null", l)),
                    W::Call(eq),
                    W::If(BlockType::Empty),
                    W::I32Const(NODE_LITERAL),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                ]);
                // Check prefix:func(...)
                c.extend(get(class, F_POS, 0));
                c.push(W::LocalSet(3));
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::I32Const(58), // ':'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                call_self("readIdent", "()Ljava/lang/String;", l, c)?;
                c.extend([
                    W::LocalTee(4),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::I32Const(40), // '('
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::LocalSet(5),
                ]);
                c.extend(get(class, F_FN, 0));
                c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                c.extend(get(class, F_FN, 0));
                c.extend([
                    W::LocalGet(2),
                    W::LocalGet(4),
                    W::Call(resolve_fn),
                    W::LocalSet(5),
                    W::End,
                    W::LocalGet(5),
                    W::RefIsNull,
                    W::I32Eqz,
                ]);
                c.extend(get(class, F_TERN, 0));
                c.extend([
                    W::I32Eqz,
                    W::I32Or,
                    W::If(BlockType::Empty),
                    W::LocalGet(5),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                throw_el("Function not found", l, c);
                c.push(W::End);
                inc_pos(class, 1, c);
                call_self("parseArgs", ARGS_DESC, l, c)?;
                c.extend([
                    W::LocalSet(6),
                    W::I32Const(NODE_FUNC),
                    W::LocalGet(4),
                    W::LocalGet(5),
                    W::LocalGet(6),
                    W::LocalGet(2),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                    W::End,
                    W::End,
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(3),
                    set(class, F_POS),
                    W::End,
                ]);
                // Check unprefixed func(...)
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::I32Const(40), // '('
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                call_self("parseArgs", ARGS_DESC, l, c)?;
                c.push(W::LocalSet(6));
                c.extend(get(class, F_FN, 0));
                c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                c.extend(get(class, F_FN, 0));
                c.extend([
                    W::Call(word("", l)),
                    W::LocalGet(2),
                    W::Call(resolve_fn),
                    W::LocalTee(5),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(NODE_FUNC),
                    W::LocalGet(2),
                    W::LocalGet(5),
                    W::LocalGet(6),
                    W::Call(word("", l)),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                    W::End,
                    // Fall back to NODE_CALL(NODE_IDENT, args)
                    W::RefNull(NULL_REF),
                    W::LocalSet(5),
                ]);
                c.extend(get(class, F_VAR, 0));
                c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                c.extend(get(class, F_VAR, 0));
                c.extend([W::LocalGet(2), W::Call(resolve_var), W::LocalSet(5), W::End]);
                c.extend([
                    W::I32Const(NODE_CALL),
                    W::I32Const(NODE_IDENT),
                    W::LocalGet(2),
                    W::LocalGet(5),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::LocalGet(6),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                    // Plain identifier
                    W::RefNull(NULL_REF),
                    W::LocalSet(5),
                ]);
                c.extend(get(class, F_VAR, 0));
                c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                c.extend(get(class, F_VAR, 0));
                c.extend([W::LocalGet(2), W::Call(resolve_var), W::LocalSet(5), W::End]);
                c.extend([
                    W::I32Const(NODE_IDENT),
                    W::LocalGet(2),
                    W::LocalGet(5),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                ]);
                return Ok(vec![
                    ValType::I32,
                    PAYLOAD,
                    ValType::I32,
                    PAYLOAD,
                    PAYLOAD,
                    PAYLOAD,
                ]);
            }
            ParseParen => {
                // locals: 1=saved (I32), 2=params (PAYLOAD), 3=id (PAYLOAD), 4=ch (I32), 5=inner (PAYLOAD)
                let list_add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
                c.extend(get(class, F_POS, 0));
                c.push(W::LocalSet(1));
                inc_pos(class, 1, c);
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::I32Const(41), // ')'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                match2(45, 62, l, c)?; // "->"
                c.push(W::If(BlockType::Empty));
                new_list(class, 2, l, c)?;
                call_self("parseAssign", NODE_DESC, l, c)?;
                c.extend([
                    W::LocalSet(5),
                    W::I32Const(NODE_LAMBDA),
                    W::LocalGet(2),
                    W::LocalGet(5),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                ]);
                throw_el("Unexpected '()'", l, c);
                c.push(W::End);
                // Speculatively try (id, id, ...) -> body
                new_list(class, 2, l, c)?;
                c.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
                call_self("readIdent", "()Ljava/lang/String;", l, c)?;
                c.extend([
                    W::LocalTee(3),
                    W::RefIsNull,
                    W::BrIf(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(list_add),
                    W::Drop,
                ]);
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::LocalTee(4),
                    W::I32Const(44), // ','
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                c.extend([
                    W::Br(1),
                    W::End,
                    W::LocalGet(4),
                    W::I32Const(41), // ')'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                match2(45, 62, l, c)?; // "->"
                c.push(W::If(BlockType::Empty));
                call_self("parseAssign", NODE_DESC, l, c)?;
                c.extend([
                    W::LocalSet(5),
                    W::I32Const(NODE_LAMBDA),
                    W::LocalGet(2),
                    W::LocalGet(5),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                    W::End,
                    W::Br(1),
                    W::End,
                    W::End,
                    // Not a lambda: restore pos to saved + 1 and parse grouped expression
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::I32Add,
                    set(class, F_POS),
                ]);
                call_self("parseExpr", NODE_DESC, l, c)?;
                c.push(W::LocalSet(5));
                match1_not(41, -1, l, c)?; // ')'
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                throw_el("Expected ')'", l, c);
                c.extend([W::End, W::LocalGet(5)]);
                return Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD]);
            }
            ParseString => {
                // locals: 1=quote, 2=pos, 3=len, 4=ch, 5=sb
                let sb_append_c = virtual_call(SB, "append", "(C)Ljava/lang/StringBuilder;", l)?;
                let sb_str = virtual_call(SB, "toString", "()Ljava/lang/String;", l)?;
                c.extend(get(class, F_POS, 0));
                c.push(W::LocalSet(2));
                c.extend(get(class, F_LEN, 0));
                c.push(W::LocalSet(3));
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(2),
                    W::Call(char_at),
                    W::LocalSet(1),
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(2),
                ]);
                new_sb(class, 5, l, c)?;
                c.extend([
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                ]);
                throw_el("Unterminated string literal", l, c);
                c.push(W::End);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(2),
                    W::Call(char_at),
                    W::LocalSet(4),
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(2),
                    W::LocalGet(4),
                    W::LocalGet(1),
                    W::I32Eq,
                    W::BrIf(1),
                    W::LocalGet(4),
                    W::I32Const(92), // '\\'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                ]);
                throw_el("Unterminated escape in string literal", l, c);
                c.push(W::End);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(2),
                    W::Call(char_at),
                    W::LocalSet(4),
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(2),
                    W::End,
                    W::LocalGet(5),
                    W::LocalGet(4),
                    W::Call(sb_append_c),
                    W::Drop,
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(2),
                    set(class, F_POS),
                    W::I32Const(NODE_LITERAL),
                    W::LocalGet(5),
                    W::Call(sb_str),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                ]);
                return Ok(vec![
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                    PAYLOAD,
                ]);
            }
            ParseNumber => {
                // locals: 1=start, 2=pos, 3=len, 4=ch, 5=isFloat, 6=text, 7=val
                c.extend(get(class, F_POS, 0));
                c.extend([W::LocalTee(1), W::LocalSet(2)]);
                c.extend(get(class, F_LEN, 0));
                c.push(W::LocalSet(3));
                let scan_digits = |c: &mut Vec<W<'static>>| {
                    c.extend([
                        W::Block(BlockType::Empty),
                        W::Loop(BlockType::Empty),
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::I32GeS,
                        W::BrIf(1),
                    ]);
                    c.extend(get(class, F_SRC, 0));
                    c.extend([
                        W::LocalGet(2),
                        W::Call(char_at),
                        W::I32Const(48),
                        W::I32Sub,
                        W::I32Const(9),
                        W::I32GtU,
                        W::BrIf(1),
                        W::LocalGet(2),
                        W::I32Const(1),
                        W::I32Add,
                        W::LocalSet(2),
                        W::Br(0),
                        W::End,
                        W::End,
                    ]);
                };
                scan_digits(c);
                // Optional fraction .digits
                c.extend([
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalGet(3),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(2),
                    W::Call(char_at),
                    W::I32Const(46), // '.'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    W::Call(char_at),
                    W::I32Const(48),
                    W::I32Sub,
                    W::I32Const(9),
                    W::I32LeU,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::LocalSet(5),
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(2),
                ]);
                scan_digits(c);
                c.extend([W::End, W::End, W::End]);
                // Optional exponent e/E [+-] digits
                c.extend([
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(2),
                    W::Call(char_at),
                    W::LocalTee(4),
                    W::I32Const(101), // 'e'
                    W::I32Eq,
                    W::LocalGet(4),
                    W::I32Const(69), // 'E'
                    W::I32Eq,
                    W::I32Or,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::LocalSet(5),
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(2),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(2),
                    W::Call(char_at),
                    W::LocalTee(4),
                    W::I32Const(43), // '+'
                    W::I32Eq,
                    W::LocalGet(4),
                    W::I32Const(45), // '-'
                    W::I32Eq,
                    W::I32Or,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(2),
                    W::End,
                    W::End,
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                ]);
                throw_el("Invalid numeric exponent", l, c);
                c.push(W::End);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(2),
                    W::Call(char_at),
                    W::I32Const(48),
                    W::I32Sub,
                    W::I32Const(9),
                    W::I32GtU,
                    W::If(BlockType::Empty),
                ]);
                throw_el("Invalid numeric exponent", l, c);
                c.push(W::End);
                scan_digits(c);
                c.extend([W::End, W::End]);
                // Update pos and extract substring
                c.extend([W::LocalGet(0), cast(class), W::LocalGet(2), set(class, F_POS)]);
                c.extend(get(class, F_SRC, 0));
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(STR, "substring", "(II)Ljava/lang/String;", l)?),
                    W::LocalSet(6),
                    W::LocalGet(5),
                    W::If(BlockType::Empty),
                    W::LocalGet(6),
                    W::Call(static_call(
                        class,
                        Builtin::Wrapper(Primitive::Double),
                        "valueOf",
                        "(Ljava/lang/String;)Ljava/lang/Double;",
                        l,
                    )?),
                    W::LocalSet(7),
                    W::Else,
                    W::Block(BlockType::Empty),
                ]);
                exceptions::open_catch(c);
                c.extend([
                    W::LocalGet(6),
                    W::Call(static_call(
                        class,
                        Builtin::Wrapper(Primitive::Long),
                        "valueOf",
                        "(Ljava/lang/String;)Ljava/lang/Long;",
                        l,
                    )?),
                    W::LocalSet(7),
                    W::Br(2),
                ]);
                exceptions::close_catch(c);
                let (bi_ty, bi_init) = collections::constructor(
                    class,
                    Builtin::Crypto(crate::wasm::bytecode::crypto::Class::BigInteger),
                    "(Ljava/lang/String;)V",
                    l,
                )?;
                c.extend([
                    W::Drop,
                    W::StructNewDefault(bi_ty),
                    W::LocalTee(7),
                    W::LocalGet(6),
                    W::Call(bi_init),
                    W::End,
                    W::End,
                    W::I32Const(NODE_LITERAL),
                    W::LocalGet(7),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                ]);
                return Ok(vec![
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                    PAYLOAD,
                    PAYLOAD,
                ]);
            }
            ParseList => {
                // locals: 1=elems (PAYLOAD), 2=ch (I32)
                let list_add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
                inc_pos(class, 1, c);
                new_list(class, 1, l, c)?;
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::I32Const(93), // ']'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                c.extend([
                    W::I32Const(NODE_LIST),
                    W::LocalGet(1),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(1),
                ]);
                call_self("parseAssign", NODE_DESC, l, c)?;
                c.extend([W::Call(list_add), W::Drop]);
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::LocalTee(2),
                    W::I32Const(44), // ','
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                c.extend([
                    W::Br(1),
                    W::End,
                    W::LocalGet(2),
                    W::I32Const(93), // ']'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                c.extend([W::Br(2), W::End]);
                throw_el("Expected ',' or ']' in list literal", l, c);
                c.extend([
                    W::End,
                    W::End,
                    W::I32Const(NODE_LIST),
                    W::LocalGet(1),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                ]);
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            ParseBrace => {
                // locals: 1=a (PAYLOAD), 2=b (PAYLOAD), 3=first (PAYLOAD), 4=ch (I32)
                let list_add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
                inc_pos(class, 1, c);
                new_list(class, 1, l, c)?;
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::I32Const(125), // '}'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                c.extend([
                    W::I32Const(NODE_SET),
                    W::LocalGet(1),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                ]);
                call_self("parseAssign", NODE_DESC, l, c)?;
                c.push(W::LocalSet(3));
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::I32Const(58), // ':'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                // Map literal
                inc_pos(class, 1, c);
                new_list(class, 2, l, c)?;
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(3),
                    W::Call(list_add),
                    W::Drop,
                    W::LocalGet(2),
                ]);
                call_self("parseAssign", NODE_DESC, l, c)?;
                c.extend([
                    W::Call(list_add),
                    W::Drop,
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                ]);
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::LocalTee(4),
                    W::I32Const(44), // ','
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                c.push(W::LocalGet(1));
                call_self("parseAssign", NODE_DESC, l, c)?;
                c.extend([W::Call(list_add), W::Drop]);
                match1_not(58, -1, l, c)?; // ':'
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                throw_el("Expected ':' in map literal", l, c);
                c.extend([W::End, W::LocalGet(2)]);
                call_self("parseAssign", NODE_DESC, l, c)?;
                c.extend([
                    W::Call(list_add),
                    W::Drop,
                    W::Br(1),
                    W::End,
                    W::LocalGet(4),
                    W::I32Const(125), // '}'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                c.extend([W::Br(2), W::End]);
                throw_el("Expected ',' or '}' in map literal", l, c);
                c.extend([
                    W::End,
                    W::End,
                    W::I32Const(NODE_MAP),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                    W::Return,
                    W::End,
                    // Set literal
                    W::LocalGet(1),
                    W::LocalGet(3),
                    W::Call(list_add),
                    W::Drop,
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                ]);
                call_self("peek", "()I", l, c)?;
                c.extend([
                    W::LocalTee(4),
                    W::I32Const(44), // ','
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                c.push(W::LocalGet(1));
                call_self("parseAssign", NODE_DESC, l, c)?;
                c.extend([
                    W::Call(list_add),
                    W::Drop,
                    W::Br(1),
                    W::End,
                    W::LocalGet(4),
                    W::I32Const(125), // '}'
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                inc_pos(class, 1, c);
                c.extend([W::Br(2), W::End]);
                throw_el("Expected ',' or '}' in set literal", l, c);
                c.extend([
                    W::End,
                    W::End,
                    W::I32Const(NODE_SET),
                    W::LocalGet(1),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(node_ty),
                ]);
                return Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32]);
            }
        }
    }
}

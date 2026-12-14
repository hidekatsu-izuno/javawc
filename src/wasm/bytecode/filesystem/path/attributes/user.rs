//! Dynamic user attributes are mutable maps of independent byte arrays.
use super::*;
use crate::wasm::bytecode::{nio, standard};
use wasm_encoder::HeapType;

const PATH: u32 = 1;
const QUERY: u32 = 2;
const VALUE: u32 = 3;

pub(super) fn if_requested(mask: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(mask),
        W::I32Const(abi::USER),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
}

fn target(layout: &Layout, follow: u32, code: &mut Vec<W<'static>>) {
    layout.path_units(PATH, code);
    code.push(W::LocalGet(QUERY));
    code.extend(standard::backing(layout.string, layout.chars));
    code.push(W::LocalGet(follow));
}

pub(super) fn read<R: Read + Seek>(
    layout: &Layout,
    follow: u32,
    status: u32,
    error: u32,
    handle: u32,
    data: u32,
    map: u32,
    put: u32,
    values: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let bytes = linker.classes.load("[B")?;
    target(layout, follow, code);
    code.extend([
        W::Call(linker.import(Import::FileUserOpen)),
        W::LocalSet(status),
        W::LocalSet(handle),
    ]);
    directory::path_errors(layout, PATH, status, error, linker, code)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(handle),
        W::RefAsNonNull,
        W::I32Const(0),
        W::ArrayNewDefault(layout.chars),
    ]);
    if values {
        code.extend([W::I32Const(0), W::ArrayNewDefault(bytes)]);
    } else {
        code.push(W::RefNull(HeapType::Concrete(bytes)));
    }
    code.extend([
        W::Call(linker.import(Import::FileUserNext)),
        W::LocalSet(status),
        W::LocalSet(data),
        W::LocalSet(QUERY),
    ]);
    directory::path_errors(layout, PATH, status, error, linker, code)?;
    code.extend([
        W::LocalGet(QUERY),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(map),
        W::LocalGet(QUERY),
        cast(layout.chars),
        W::StructNew(linker.runtime_string()),
    ]);
    if values {
        code.push(W::LocalGet(data));
    }
    code.extend([W::Call(put), W::Drop, W::Br(0), W::End, W::End]);
    Ok(())
}

pub(super) fn write<R: Read + Seek>(
    layout: &Layout,
    follow: u32,
    status: u32,
    error: u32,
    data: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let bytes = linker.classes.load("[B")?;
    let ty = Builtin::Nio(nio::Class::ByteBuffer);
    let class = linker.classes.load_builtin(ty);
    let buffer = nio::Layout::load(linker)?;
    nonnull(VALUE, linker, code);
    code.extend([
        W::LocalGet(VALUE),
        W::RefTestNonNull(HeapType::Concrete(bytes)),
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::LocalSet(data),
        W::Else,
        W::LocalGet(VALUE),
    ]);
    linker.checked_cast(class, data, code);
    code.push(W::Drop);
    // Consume the original buffer only after the host write succeeds.
    buffer.remaining(VALUE, code);
    code.extend([
        W::LocalTee(status),
        W::I32Const(abi::XATTR_MAX as i32),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::I32Const(crate::wasm::archive_runtime::filesystem::path_io::FAILED),
        W::LocalSet(status),
    ]);
    directory::path_errors(layout, PATH, status, error, linker, code)?;
    code.extend([
        W::End,
        W::LocalGet(VALUE),
        W::Call(virtual_call(
            ty,
            "duplicate",
            "()Ljava/nio/ByteBuffer;",
            linker,
        )?),
        W::LocalGet(status),
        W::ArrayNewDefault(bytes),
        W::LocalTee(data),
        W::Call(virtual_call(
            ty,
            "get",
            "([B)Ljava/nio/ByteBuffer;",
            linker,
        )?),
        W::Drop,
        W::End,
    ]);
    target(layout, follow, code);
    code.extend([
        W::LocalGet(data),
        cast(bytes),
        W::Call(linker.import(Import::FileUserWrite)),
        W::LocalSet(status),
    ]);
    directory::path_errors(layout, PATH, status, error, linker, code)?;
    code.extend([
        W::LocalGet(VALUE),
        W::RefTestNonNull(HeapType::Concrete(bytes)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    buffer.set(VALUE, nio::POSITION, code, |code| {
        buffer.get(VALUE, nio::LIMIT, code)
    });
    code.push(W::End);
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::wasm::bytecode) enum Method {
    List,
    Size,
    Read,
    Write,
    Delete,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use super::super::system::EXTERN;
        use crate::wasm::bytecode::documents::field;
        const FOLLOW: u32 = 4;
        const STATUS: u32 = 5;
        const ERROR: u32 = 6;
        const HANDLE: u32 = 7;
        const DATA: u32 = 8;
        const COUNT: u32 = 9;
        const NAME: u32 = 10;
        let layout = Layout::new(linker)?;
        let view = linker
            .classes
            .load_builtin(Builtin::NioPath(Class::BasicFile(UserView)));
        let buffer = nio::Layout::load(linker)?;
        // Move Java arguments into the same slots used by the named attribute calls.
        let parameters = match self {
            Self::List => 1,
            Self::Read | Self::Write => 3,
            Self::Size | Self::Delete => 2,
        };
        let mut locals = vec![PAYLOAD; 4 - parameters];
        locals.extend([
            ValType::I32,
            ValType::I32,
            PAYLOAD,
            EXTERN,
            PAYLOAD,
            ValType::I32,
        ]);
        if self != Self::List && self != Self::Write {
            locals.push(PAYLOAD);
            code.extend([W::LocalGet(1), W::LocalSet(NAME)]);
        }
        if parameters == 3 {
            nonnull(2, linker, code);
            code.extend([W::LocalGet(2), W::LocalSet(VALUE)]);
        }
        if self == Self::List {
            code.push(W::Call(concat::word("user:*", linker)));
        } else {
            nonnull(1, linker, code);
            code.extend([
                W::Call(concat::word("user:", linker)),
                W::LocalGet(1),
                W::Call(linker.concatenate_strings(2)),
            ]);
        }
        code.push(W::LocalSet(QUERY));
        field(view, 0, 0, code);
        code.push(W::LocalSet(PATH));
        field(view, 1, 0, code);
        code.push(W::LocalSet(FOLLOW));
        match self {
            Self::List => {
                let list = Builtin::Collections(collections::Class::ArrayList);
                let (class, init) = input::construct(list, "()V", linker)?;
                let add = virtual_call(list, "add", "(Ljava/lang/Object;)Z", linker)?;
                code.extend([
                    W::StructNewDefault(class),
                    W::LocalTee(VALUE),
                    W::Call(init),
                ]);
                read(
                    &layout, FOLLOW, STATUS, ERROR, HANDLE, DATA, VALUE, add, false, linker, code,
                )?;
                code.extend([
                    W::LocalGet(VALUE),
                    W::Call(input::call(
                        Builtin::Collections(collections::Class::Collections),
                        "unmodifiableList",
                        "(Ljava/util/List;)Ljava/util/List;",
                        linker,
                    )?),
                ]);
            }
            Self::Write => {
                buffer.remaining(VALUE, code);
                code.push(W::LocalSet(COUNT));
                write(&layout, FOLLOW, STATUS, ERROR, DATA, linker, code)?;
                code.push(W::LocalGet(COUNT));
            }
            Self::Read | Self::Size | Self::Delete => {
                let op = match self {
                    Self::Read => {
                        buffer.read_only(VALUE, code);
                        code.push(W::If(BlockType::Empty));
                        exceptions::throw_new_with_message(
                            linker.exception(Builtin::IllegalArgumentException),
                            W::Call(concat::word("Read-only buffer", linker)),
                            code,
                        );
                        code.push(W::End);
                        abi::USER_READ
                    }
                    Self::Size => abi::USER_SIZE,
                    _ => abi::USER_DELETE,
                };
                target(&layout, FOLLOW, code);
                code.extend([
                    W::I32Const(op),
                    W::I32Const(0),
                    W::ArrayNewDefault(linker.classes.load("[B")?),
                    W::Call(linker.import(Import::FileUserValue)),
                    W::LocalSet(STATUS),
                    W::LocalSet(COUNT),
                    W::LocalSet(DATA),
                ]);
                let prefix = match self {
                    Self::Read => "Error reading extended attribute '",
                    Self::Size => "Unable to get size of extended attribute '",
                    _ => "Unable to delete extended attribute '",
                };
                let (class, init) = input::construct(
                    Builtin::IoException(exceptions::io::Class::FileSystem),
                    exceptions::io::FILES_REASON,
                    linker,
                )?;
                let failure = |reason: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>| {
                    code.extend([
                        W::If(BlockType::Empty),
                        W::StructNewDefault(class),
                        W::LocalTee(ERROR),
                    ]);
                    field(layout.path, 0, PATH, code);
                    code.extend([
                        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
                        W::Call(concat::word(prefix, linker)),
                        W::LocalGet(NAME),
                        W::Call(concat::word(reason, linker)),
                        W::Call(linker.concatenate_strings(3)),
                        W::Call(init),
                        W::LocalGet(ERROR),
                        W::Throw(exceptions::TAG),
                        W::End,
                    ]);
                };
                code.extend([
                    W::LocalGet(COUNT),
                    W::I32Const(abi::USER_NO_DATA_LENGTH),
                    W::I32Eq,
                ]);
                failure("': No data available", linker, code);
                if self == Self::Read {
                    buffer.remaining(VALUE, code);
                    code.extend([W::LocalGet(COUNT), W::I32LtU]);
                    failure("': Insufficient space in buffer", linker, code);
                }
                directory::path_errors(&layout, PATH, STATUS, ERROR, linker, code)?;
                if self == Self::Read {
                    code.extend([
                        W::LocalGet(VALUE),
                        W::LocalGet(DATA),
                        W::Call(virtual_call(
                            Builtin::Nio(nio::Class::ByteBuffer),
                            "put",
                            "([B)Ljava/nio/ByteBuffer;",
                            linker,
                        )?),
                        W::Drop,
                    ]);
                }
                if self != Self::Delete {
                    code.push(W::LocalGet(COUNT));
                }
            }
        }
        Ok(locals)
    }
}

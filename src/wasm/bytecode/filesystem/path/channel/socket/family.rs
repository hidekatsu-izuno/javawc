//! Standard IP protocol families for TCP channels.

use super::super::{Body, Builtin, Import, Linker, Read, Result, Seek, ValType, W, field, nonnull};
use super::{Kind, builtin, cast_heap, fail_if, socket};
use crate::wasm::bytecode::enums;

pub(in crate::wasm::bytecode) fn constants(release: u16) -> &'static [&'static str] {
    if release >= 16 {
        &["INET", "INET6", "UNIX"]
    } else {
        &["INET", "INET6"]
    }
}

pub(super) fn enum_method<R: Read + Seek>(
    by_name: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let class = builtin(Kind::StandardFamily);
    if by_name {
        enums::value_of(class, linker, &mut code);
    } else {
        enums::values(class, linker, &mut code)?;
    }
    code.push(W::End);
    Ok(Body::new([], code))
}

pub(super) fn open<R: Read + Seek>(
    server: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    super::provider::open_tcp(server, true, linker, &mut code)?;
    code.push(W::End);
    Ok(Body::new([], code))
}

pub(super) fn open_for_provider<R: Read + Seek>(
    server: bool,
    provider: u32,
    argument: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    open_family(server, W::LocalGet(provider), argument, linker, code)?;
    Ok(vec![ValType::I32])
}

fn open_family<R: Read + Seek>(
    server: bool,
    provider: W<'static>,
    argument: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let fd = argument + 1;
    let family = linker.classes.load_builtin(builtin(Kind::StandardFamily));
    let enumeration = linker.classes.load_builtin(Builtin::Enum);
    nonnull(argument, linker, code);
    code.extend([
        W::LocalGet(argument),
        W::RefTestNonNull(cast_heap(family)),
        W::I32Eqz,
    ]);
    fail_if(Builtin::UnsupportedOperationException, linker, code);
    field(enumeration, 1, argument, code);
    code.extend([W::LocalTee(fd), W::I32Const(1), W::I32GtU]);
    fail_if(Builtin::UnsupportedOperationException, linker, code);
    code.extend([
        W::LocalGet(fd),
        W::Call(linker.import(Import::NioSocketOpenFamily)),
        W::LocalTee(fd),
        W::I32Const(socket::NO_FAMILY),
        W::I32Eq,
    ]);
    fail_if(Builtin::UnsupportedOperationException, linker, code);
    code.extend([W::LocalGet(fd), W::I32Const(0), W::I32LtS]);
    fail_if(Builtin::IOException, linker, code);
    let class = linker.classes.load_builtin(builtin(if server {
        Kind::NativeServer
    } else {
        Kind::Native
    }));
    linker.reflect_allocate(class)?;
    if server {
        super::server::make_server_with_provider(class, provider, fd, false, code);
    } else {
        super::make_socket_with_provider(class, provider, fd, 0, W::RefNull(super::NULL_REF), code);
    }
    Ok(())
}

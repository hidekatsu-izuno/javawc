//! Canonical ABI adapter for WASI files used by the HTTP client and Servlet runtime.

mod channel;
mod descriptors;

use wasm_encoder::{
    BlockType, CodeSection, ConstExpr, CustomSection, EntityType, ExportKind, ExportSection,
    Function, FunctionSection, GlobalSection, GlobalType, ImportSection, Instruction as W, Module,
    TypeSection, ValType,
};
use wit_parser::Resolve;

use crate::wasm::http::{http_error, mem};
use crate::wasm::{Result, component, file_descriptor::Host, memory};

const FILESYSTEM: &str = "wasi:filesystem/types@0.2.0";
const UNIX_FILESYSTEM: &str = "javawc:runtime/unix-filesystem@0.1.0";
const FILE_MAPPING: &str = "javawc:runtime/file-mapping@0.1.0";
const FILE_CHANNEL: &str = "javawc:runtime/file-channel@0.1.0";
const FILE_LOCKS: &str = "javawc:runtime/file-locks@0.1.0";
const FILE_DIRECT: &str = "javawc:runtime/file-direct@0.1.0";
const FILE_COPY: &str = "javawc:runtime/file-copy@0.1.0";
const STREAMS: &str = "wasi:io/streams@0.2.0";
const PREOPENS: i32 = 128;
const RESULT: i32 = 0;
const BUFFER: i32 = memory::START;
const PATH_CAPACITY: i32 = 16_384;
const RENAME_TARGET: i32 = BUFFER + PATH_CAPACITY;
const ARENA_START: i32 = RENAME_TARGET + PATH_CAPACITY;
const ARENA: u32 = 0;
const BAD_DESCRIPTOR: i32 = -2 - 3;
const TOO_LONG: i32 = -2 - 18;

pub(in crate::wasm) fn link(
    app: Vec<u8>,
    exports: impl Iterator<Item = &'static str>,
) -> Result<Vec<u8>> {
    let exports: Vec<_> = exports.collect();
    if exports.is_empty() {
        Ok(app)
    } else {
        let permissions = exports.contains(&Host::UnixQueryAt.name());
        let mapping = exports.contains(&Host::Map.name());
        let transfers = exports.contains(&Host::ChannelTransfer.name());
        let locking =
            exports.contains(&Host::FileLock.name()) || exports.contains(&Host::FileUnlock.name());
        let direct = exports.contains(&Host::ChannelDirect.name());
        let copy_range = exports.contains(&Host::ChannelCopy.name());
        let file_identity = exports.contains(&Host::FileIdentity.name());
        let duplicate = exports.contains(&Host::Duplicate.name());
        component::link_adapter(
            app,
            "javawc-filesystem",
            build(
                permissions,
                mapping,
                transfers,
                locking,
                direct,
                copy_range,
                file_identity,
                duplicate,
            )?,
            exports.into_iter(),
        )
    }
}

const EXPORTS: [&str; 49] = [
    "javawc-fs-directories",
    "javawc-fs-directory-handle",
    "javawc-fs-directory-name-length",
    "javawc-fs-directory-name-byte",
    "javawc-fs-release-directories",
    "javawc-fs-stage-byte",
    "javawc-fs-open-at",
    "javawc-fs-stat-size",
    "javawc-fs-read-at",
    "javawc-fs-read-byte",
    "javawc-fs-write-at",
    "javawc-fs-append",
    "javawc-fs-sync",
    "javawc-fs-close",
    "javawc-fs-unlink-at",
    Host::Close.name(),
    Host::Sync.name(),
    Host::Kind.name(),
    Host::SeekRelative.name(),
    Host::ReadNext.name(),
    Host::OpenAt.name(),
    Host::WriteNext.name(),
    Host::SeekAbsolute.name(),
    Host::SetSize.name(),
    Host::SyncData.name(),
    Host::StatAt.name(),
    Host::PathSize.name(),
    Host::PathModified.name(),
    Host::ReadLinkAt.name(),
    Host::LinkByte.name(),
    Host::MkdirAt.name(),
    Host::RmdirAt.name(),
    Host::RenameAt.name(),
    Host::SetPathModified.name(),
    Host::OpenDirectoryAt.name(),
    Host::ReadDirectoryEntry.name(),
    Host::DirectoryEntryByte.name(),
    Host::CloseDirectory.name(),
    Host::UnixQueryAt.name(),
    Host::Map.name(),
    Host::ChannelTransfer.name(),
    Host::ChannelSize.name(),
    Host::FileLock.name(),
    Host::FileUnlock.name(),
    Host::ChannelDirect.name(),
    Host::ChannelCopy.name(),
    Host::FileIdentity.name(),
    Host::FileIdentityWord.name(),
    Host::Duplicate.name(),
];

fn build(
    permissions: bool,
    mapping: bool,
    transfers: bool,
    locking: bool,
    direct: bool,
    copy_range: bool,
    file_identity: bool,
    duplicate: bool,
) -> Result<Vec<u8>> {
    use ValType::{I32, I64};

    let mut resolve = Resolve::default();
    resolve
        .push_str("io.wit", include_str!("io.wit"))
        .map_err(http_error)?;
    resolve
        .push_str("clock.wit", include_str!("clock.wit"))
        .map_err(http_error)?;
    resolve
        .push_str("fs.wit", include_str!("filesystem/interfaces.wit"))
        .map_err(http_error)?;
    if permissions || mapping || transfers || locking || direct || copy_range || file_identity {
        resolve
            .push_str(
                "unix-filesystem.wit",
                include_str!("filesystem/unix-filesystem.wit"),
            )
            .map_err(http_error)?;
    }

    let mut types = TypeSection::new();
    descriptors::types(&mut types);
    let mut imports = ImportSection::new();
    let mut import = |module, name, params: &[ValType], results: &[ValType]| {
        let index = imports.len();
        let ty = types.len();
        types
            .ty()
            .function(params.iter().copied(), results.iter().copied());
        imports.import(module, name, EntityType::Function(ty));
        index
    };
    let dirs = import(
        "wasi:filesystem/preopens@0.2.0",
        "get-directories",
        &[I32],
        &[],
    );
    let open = import(FILESYSTEM, "[method]descriptor.open-at", &[I32; 7], &[]);
    let stat = import(FILESYSTEM, "[method]descriptor.stat", &[I32; 2], &[]);
    let stat_at = import(FILESYSTEM, "[method]descriptor.stat-at", &[I32; 5], &[]);
    let readlink_at = import(FILESYSTEM, "[method]descriptor.readlink-at", &[I32; 4], &[]);
    let read = import(
        FILESYSTEM,
        "[method]descriptor.read",
        &[I32, I64, I64, I32],
        &[],
    );
    let write = import(
        FILESYSTEM,
        "[method]descriptor.write",
        &[I32, I32, I32, I64, I32],
        &[],
    );
    let append = import(
        FILESYSTEM,
        "[method]descriptor.append-via-stream",
        &[I32, I32],
        &[],
    );
    let close = import(FILESYSTEM, "[resource-drop]descriptor", &[I32], &[]);
    let unlink = import(
        FILESYSTEM,
        "[method]descriptor.unlink-file-at",
        &[I32; 4],
        &[],
    );
    let mkdir_at = import(
        FILESYSTEM,
        "[method]descriptor.create-directory-at",
        &[I32; 4],
        &[],
    );
    let rmdir_at = import(
        FILESYSTEM,
        "[method]descriptor.remove-directory-at",
        &[I32; 4],
        &[],
    );
    let rename_at = import(FILESYSTEM, "[method]descriptor.rename-at", &[I32; 7], &[]);
    let set_times_at = import(
        FILESYSTEM,
        "[method]descriptor.set-times-at",
        &[I32, I32, I32, I32, I32, I64, I32, I32, I64, I32, I32],
        &[],
    );
    let sync = import(FILESYSTEM, "[method]descriptor.sync", &[I32, I32], &[]);
    let sync_data = import(FILESYSTEM, "[method]descriptor.sync-data", &[I32, I32], &[]);
    let set_size = import(
        FILESYSTEM,
        "[method]descriptor.set-size",
        &[I32, I64, I32],
        &[],
    );
    let read_directory = import(
        FILESYSTEM,
        "[method]descriptor.read-directory",
        &[I32; 2],
        &[],
    );
    let read_entry = import(
        FILESYSTEM,
        "[method]directory-entry-stream.read-directory-entry",
        &[I32; 2],
        &[],
    );
    let close_directory = import(
        FILESYSTEM,
        "[resource-drop]directory-entry-stream",
        &[I32],
        &[],
    );
    let write_stream = import(
        STREAMS,
        "[method]output-stream.blocking-write-and-flush",
        &[I32; 4],
        &[],
    );
    let drop_stream = import(STREAMS, "[resource-drop]output-stream", &[I32], &[]);
    let drop_error = import("wasi:io/error@0.2.0", "[resource-drop]error", &[I32], &[]);
    let query_at = permissions.then(|| import(UNIX_FILESYSTEM, "query-at", &[I32; 5], &[I64]));
    let map_file =
        mapping.then(|| import(FILE_MAPPING, "map-file", &[I32, I32, I64, I64, I32], &[I64]));
    let transfer = transfers.then(|| {
        let signature = &[I32, I64, I32, I64, I32];
        (
            import(FILE_CHANNEL, "transfer", signature, &[I64]),
            import(FILE_CHANNEL, "transfer-standard", signature, &[I64]),
        )
    });
    let locks = locking.then(|| {
        (
            import(FILE_LOCKS, "lock", &[I32, I32, I64, I64, I32], &[I32]),
            import(FILE_LOCKS, "unlock", &[I32, I64, I64], &[I32]),
            import(FILE_LOCKS, "close", &[I32], &[I32]),
        )
    });
    let direct = direct.then(|| {
        (
            import(FILE_DIRECT, "enable", &[I32; 2], &[I32]),
            import(FILE_DIRECT, "close", &[I32], &[]),
        )
    });
    let copy_range =
        copy_range.then(|| import(FILE_COPY, "copy-range", &[I32, I32, I64, I64, I64], &[I64]));
    let file_identity = file_identity.then(|| import(FILE_COPY, "identity", &[I32; 2], &[]));

    let mut world = String::from(
        "package javawc:filesystem; world host {\n\
        import wasi:filesystem/types@0.2.0;\n\
        import wasi:filesystem/preopens@0.2.0;\n\
        import wasi:io/streams@0.2.0;\n\
        import wasi:io/error@0.2.0;\n",
    );
    if permissions {
        world.push_str(&format!("import {UNIX_FILESYSTEM};\n"));
    }
    if mapping {
        world.push_str(&format!("import {FILE_MAPPING};\n"));
    }
    if transfers {
        world.push_str(&format!("import {FILE_CHANNEL};\n"));
    }
    if locking {
        world.push_str(&format!("import {FILE_LOCKS};\n"));
    }
    if direct.is_some() {
        world.push_str(&format!("import {FILE_DIRECT};\n"));
    }
    if copy_range.is_some() || file_identity.is_some() {
        world.push_str(&format!("import {FILE_COPY};\n"));
    }
    let mut functions = FunctionSection::new();
    let mut exports_section = ExportSection::new();
    let mut code = CodeSection::new();
    let register = imports.len();
    let find_descriptor = register + 1;
    let find_entry = register + 2;
    descriptors::functions(&mut types, &mut functions, &mut code, close, find_entry);
    let base_descriptor = imports.len() + functions.len();
    functions.function(types.len());
    types.ty().function([I32], [I32]);
    code.function(&lookup_base(find_descriptor));
    let mut names = EXPORTS.into_iter().filter(|&name| {
        (permissions || name != Host::UnixQueryAt.name())
            && (mapping || name != Host::Map.name())
            && (transfers || name != Host::ChannelTransfer.name())
            && (locking || (name != Host::FileLock.name() && name != Host::FileUnlock.name()))
            && (direct.is_some() || name != Host::ChannelDirect.name())
            && (copy_range.is_some() || name != Host::ChannelCopy.name())
            && (file_identity.is_some()
                || (name != Host::FileIdentity.name() && name != Host::FileIdentityWord.name()))
            && (duplicate || name != Host::Duplicate.name())
    });
    let mut add = |params: &[ValType], result: Option<ValType>, body: Function| {
        let name = names.next().unwrap();
        let ty_name = |ty| if ty == I32 { "s32" } else { "s64" };
        let args = params
            .iter()
            .enumerate()
            .map(|(i, &ty)| format!("arg{i}: {}", ty_name(ty)))
            .collect::<Vec<_>>()
            .join(", ");
        world.push_str(&format!("export {name}: func({args})"));
        if let Some(ty) = result {
            world.push_str(&format!(" -> {}", ty_name(ty)));
        }
        world.push_str(";\n");
        let index = imports.len() + functions.len();
        exports_section.export(name, ExportKind::Func, index);
        functions.function(types.len());
        types.ty().function(params.iter().copied(), result);
        code.function(&body);
        index
    };

    add(
        &[],
        Some(I32),
        body(
            [],
            [
                W::I32Const(ARENA_START),
                W::GlobalSet(ARENA),
                W::I32Const(PREOPENS),
                W::Call(dirs),
                W::I32Const(PREOPENS),
                W::I32Load(mem(4, 2)),
            ],
        ),
    );
    add(
        &[I32],
        Some(I32),
        body([], [W::LocalGet(0), W::I32Const(-1), W::I32Xor]),
    );
    add(
        &[I32],
        Some(I32),
        body([], entry(0).into_iter().chain([W::I32Load(mem(8, 2))])),
    );
    add(
        &[I32, I32],
        Some(I32),
        body(
            [],
            entry(0).into_iter().chain([
                W::I32Load(mem(4, 2)),
                W::LocalGet(1),
                W::I32Add,
                W::I32Load8U(mem(0, 0)),
            ]),
        ),
    );
    add(
        &[],
        None,
        body(
            [I32],
            [
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(0),
                W::I32Const(PREOPENS),
                W::I32Load(mem(4, 2)),
                W::I32GeU,
                W::BrIf(1),
            ]
            .into_iter()
            .chain(entry(0))
            .chain([
                W::I32Load(mem(0, 2)),
                W::Call(close),
                W::LocalGet(0),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(0),
                W::Br(0),
                W::End,
                W::End,
                W::I32Const(PREOPENS),
                W::I32Const(0),
                W::I32Store(mem(4, 2)),
            ]),
        ),
    );
    add(
        &[I32, I32],
        None,
        body(
            [],
            [
                W::I32Const(BUFFER),
                W::LocalGet(0),
                W::I32Add,
                W::LocalGet(1),
                W::I32Store8(mem(0, 0)),
            ],
        ),
    );
    let open_at = add(
        &[I32; 5],
        Some(I32),
        body(
            [],
            checked_handle(base_descriptor, None, I32)
                .chain([
                    W::LocalGet(2),
                    W::I32Const(BUFFER),
                    W::LocalGet(1),
                    W::LocalGet(3),
                    W::LocalGet(4),
                    W::I32Const(RESULT),
                    W::Call(open),
                ])
                .chain(error_result(4, I32))
                .chain([
                    W::I32Const(RESULT),
                    W::I32Load(mem(4, 2)),
                    W::Call(register),
                ]),
        ),
    );
    let stat_size = add(
        &[I32],
        Some(I64),
        body(
            [],
            checked_handle(find_descriptor, Some(0), I64)
                .chain([W::I32Const(RESULT), W::Call(stat)])
                .chain(error_result(8, I64))
                .chain([
                    W::I32Const(RESULT),
                    W::I32Load8U(mem(8, 0)),
                    W::I32Const(6),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::I64Const(-1),
                    W::Return,
                    W::End,
                    W::I32Const(RESULT),
                    W::I64Load(mem(24, 3)),
                ]),
        ),
    );
    let read_at = add(
        &[I32, I32, I64],
        Some(I32),
        body(
            [],
            [W::I32Const(ARENA_START), W::GlobalSet(ARENA)]
                .into_iter()
                .chain(checked_handle(find_descriptor, Some(0), I32))
                .chain([
                    W::LocalGet(1),
                    W::I64ExtendI32U,
                    W::LocalGet(2),
                    W::I32Const(RESULT),
                    W::Call(read),
                ])
                .chain(error_result(4, I32))
                .chain([
                    W::I32Const(RESULT),
                    W::I32Load(mem(8, 2)),
                    W::I32Eqz,
                    W::I32Const(RESULT),
                    W::I32Load8U(mem(12, 0)),
                    W::I32And,
                    W::If(BlockType::Empty),
                    W::I32Const(-1),
                    W::Return,
                    W::End,
                    W::I32Const(RESULT),
                    W::I32Load(mem(8, 2)),
                ]),
        ),
    );
    add(
        &[I32],
        Some(I32),
        body(
            [],
            [
                W::I32Const(RESULT),
                W::I32Load(mem(4, 2)),
                W::LocalGet(0),
                W::I32Add,
                W::I32Load8U(mem(0, 0)),
            ],
        ),
    );
    let write_at = add(
        &[I32, I32, I64],
        Some(I32),
        body(
            [],
            checked_handle(find_descriptor, Some(0), I32)
                .chain([
                    W::I32Const(BUFFER),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::I32Const(RESULT),
                    W::Call(write),
                ])
                .chain(error_result(8, I32))
                .chain([W::I32Const(RESULT), W::I64Load(mem(8, 3)), W::I32WrapI64]),
        ),
    );
    let append_staged = add(
        &[I32, I32],
        Some(I32),
        body(
            [I32],
            checked_handle(find_descriptor, Some(0), I32)
                .chain([W::I32Const(RESULT), W::Call(append)])
                .chain(error_result(4, I32))
                .chain([
                    W::I32Const(RESULT),
                    W::I32Load(mem(4, 2)),
                    W::LocalTee(2),
                    W::I32Const(BUFFER),
                    W::LocalGet(1),
                    W::I32Const(RESULT),
                    W::Call(write_stream),
                    W::LocalGet(2),
                    W::Call(drop_stream),
                    W::I32Const(RESULT),
                    W::I32Load8U(mem(0, 0)),
                    W::If(BlockType::Empty),
                    W::I32Const(RESULT),
                    W::I32Load8U(mem(4, 0)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(RESULT),
                    W::I32Load(mem(8, 2)),
                    W::Call(drop_error),
                    W::End,
                    W::I32Const(-2),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                ]),
        ),
    );
    let sync_descriptor = add(
        &[I32, I32],
        Some(I32),
        body(
            [],
            checked_handle(find_descriptor, Some(0), I32)
                .chain([
                    W::LocalSet(0),
                    W::LocalGet(1),
                    W::I32Const(2),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::I32Const(RESULT),
                    W::Call(sync),
                    W::Else,
                    W::LocalGet(0),
                    W::I32Const(RESULT),
                    W::Call(sync_data),
                    W::End,
                ])
                .chain(error_result(1, I32))
                .chain([W::I32Const(0)]),
        ),
    );
    let mut close_if_live = vec![
        W::LocalGet(0),
        W::I32Const(1),
        W::Call(find_descriptor),
        W::LocalTee(0),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
    ];
    if let Some((_, close_direct)) = direct {
        close_if_live.extend([W::LocalGet(0), W::Call(close_direct)]);
    }
    if let Some((_, _, close_locks)) = locks {
        close_if_live.extend([W::LocalGet(0), W::Call(close_locks)]);
    } else {
        close_if_live.push(W::I32Const(0));
    }
    close_if_live.extend([W::LocalGet(0), W::Call(close)]);
    add(
        &[I32],
        None,
        body(
            [],
            close_if_live.clone().into_iter().chain([W::Drop, W::End]),
        ),
    );
    add(
        &[I32, I32],
        Some(I32),
        body(
            [],
            checked_handle(base_descriptor, None, I32)
                .chain([
                    W::I32Const(BUFFER),
                    W::LocalGet(1),
                    W::I32Const(RESULT),
                    W::Call(unlink),
                ])
                .chain(error_result(1, I32))
                .chain([W::I32Const(0)]),
        ),
    );
    add(
        &[I32],
        Some(I32),
        body(
            [],
            close_if_live.into_iter().chain([
                W::Return,
                W::End,
                W::LocalGet(0),
                W::I32Const(descriptors::STILL_OPEN),
                W::I32Ne,
                W::If(BlockType::Result(I32)),
                W::I32Const(BAD_DESCRIPTOR),
                W::Else,
                W::I32Const(0),
                W::End,
            ]),
        ),
    );
    add(
        &[I32],
        Some(I32),
        body(
            [],
            [W::LocalGet(0), W::I32Const(2), W::Call(sync_descriptor)],
        ),
    );
    let kind = add(
        &[I32],
        Some(I32),
        body(
            [],
            [
                // Preview 2's standard streams have no filesystem descriptor.
                W::LocalGet(0),
                W::I32Const(2),
                W::I32LeU,
                W::If(BlockType::Empty),
                W::I32Const(2),
                W::Return,
                W::End,
            ]
            .into_iter()
            .chain(checked_handle(find_descriptor, Some(0), I32))
            .chain([W::I32Const(RESULT), W::Call(stat)])
            .chain(error_result(8, I32))
            .chain([W::I32Const(RESULT), W::I32Load8U(mem(8, 0))]),
        ),
    );
    add(&[I32, I64], Some(I64), seek(find_entry, kind, true));
    add(
        &[I32, I32],
        Some(I32),
        transfer_next(find_entry, read_at, None),
    );
    add(
        &[I32; 6],
        Some(I32),
        // WASI 0.2 opens a writable descriptor and applies append semantics
        // at the write, through append-via-stream.
        body([], (0..5).map(W::LocalGet).chain([W::Call(open_at)])),
    );
    add(
        &[I32; 3],
        Some(I32),
        transfer_next(find_entry, write_at, Some((append_staged, stat_size))),
    );
    add(&[I32, I64], Some(I64), seek(find_entry, kind, false));
    add(
        &[I32, I64],
        Some(I32),
        body(
            [],
            checked_handle(find_descriptor, Some(0), I32)
                .chain([W::LocalGet(1), W::I32Const(RESULT), W::Call(set_size)])
                .chain(error_result(1, I32))
                .chain([W::I32Const(0)]),
        ),
    );
    add(
        &[I32],
        Some(I32),
        body(
            [],
            [W::LocalGet(0), W::I32Const(1), W::Call(sync_descriptor)],
        ),
    );
    add(
        &[I32; 3],
        Some(I32),
        body(
            [],
            checked_handle(base_descriptor, None, I32)
                .chain([
                    W::LocalGet(2),
                    W::I32Const(BUFFER),
                    W::LocalGet(1),
                    W::I32Const(RESULT),
                    W::Call(stat_at),
                ])
                .chain(error_result(8, I32))
                .chain([W::I32Const(RESULT), W::I32Load8U(mem(8, 0))]),
        ),
    );
    add(
        &[],
        Some(I64),
        body([], [W::I32Const(RESULT), W::I64Load(mem(24, 3))]),
    );
    add(
        &[],
        Some(I64),
        body(
            [],
            [
                W::I32Const(RESULT),
                W::I32Load8U(mem(56, 0)),
                W::If(BlockType::Result(I64)),
                W::I32Const(RESULT),
                W::I64Load(mem(64, 3)),
                W::I64Const(1_000),
                W::I64Mul,
                W::I32Const(RESULT),
                W::I32Load(mem(72, 2)),
                W::I64ExtendI32U,
                W::I64Const(1_000_000),
                W::I64DivU,
                W::I64Add,
                W::Else,
                W::I64Const(0),
                W::End,
            ],
        ),
    );
    add(
        &[I32; 2],
        Some(I32),
        body(
            [I32],
            checked_handle(base_descriptor, None, I32)
                .chain([
                    // Keep the preopens live while readlink allocates its result.
                    // The guest consumes the result before its next filesystem call.
                    W::GlobalGet(ARENA),
                    W::LocalSet(2),
                    W::I32Const(BUFFER),
                    W::LocalGet(1),
                    W::I32Const(RESULT),
                    W::Call(readlink_at),
                    W::LocalGet(2),
                    W::GlobalSet(ARENA),
                ])
                .chain(error_result(4, I32))
                .chain([
                    W::I32Const(RESULT),
                    W::I32Load(mem(8, 2)),
                    W::LocalTee(0),
                    W::I32Const(PATH_CAPACITY),
                    W::I32GtU,
                    W::If(BlockType::Empty),
                    W::I32Const(TOO_LONG),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                ]),
        ),
    );
    add(
        &[I32],
        Some(I32),
        body(
            [],
            [
                W::I32Const(RESULT),
                W::I32Load(mem(4, 2)),
                W::LocalGet(0),
                W::I32Add,
                W::I32Load8U(mem(0, 0)),
            ],
        ),
    );

    for operation in [mkdir_at, rmdir_at] {
        add(
            &[I32; 2],
            Some(I32),
            body(
                [],
                checked_handle(base_descriptor, None, I32)
                    .chain([
                        W::I32Const(BUFFER),
                        W::LocalGet(1),
                        W::I32Const(RESULT),
                        W::Call(operation),
                    ])
                    .chain(error_result(1, I32))
                    .chain([W::I32Const(0)]),
            ),
        );
    }
    add(
        &[I32; 4],
        Some(I32),
        body(
            [],
            checked_handle(base_descriptor, None, I32)
                .chain([W::I32Const(BUFFER), W::LocalGet(1)])
                .chain(checked_handle_at(base_descriptor, None, I32, 2))
                .chain([
                    W::I32Const(RENAME_TARGET),
                    W::LocalGet(3),
                    W::I32Const(RESULT),
                    W::Call(rename_at),
                ])
                .chain(error_result(1, I32))
                .chain([W::I32Const(0)]),
        ),
    );
    add(
        &[I32, I32, I64],
        Some(I32),
        body(
            [],
            checked_handle(base_descriptor, None, I32)
                .chain([
                    W::I32Const(1), // Follow the final symlink.
                    W::I32Const(BUFFER),
                    W::LocalGet(1),
                    W::I32Const(0), // Leave atime unchanged.
                    W::I64Const(0),
                    W::I32Const(0),
                    W::I32Const(2), // Set mtime to the supplied datetime.
                    W::LocalGet(2),
                    W::I64Const(1_000),
                    W::I64DivU,
                    W::LocalGet(2),
                    W::I64Const(1_000),
                    W::I64RemU,
                    W::I32WrapI64,
                    W::I32Const(1_000_000),
                    W::I32Mul,
                    W::I32Const(RESULT),
                    W::Call(set_times_at),
                ])
                .chain(error_result(1, I32))
                .chain([W::I32Const(0)]),
        ),
    );

    add(
        &[I32; 2],
        Some(I32),
        body(
            [],
            checked_handle(base_descriptor, None, I32)
                .chain([
                    W::I32Const(1), // Follow the final symlink.
                    W::I32Const(BUFFER),
                    W::LocalGet(1),
                    W::I32Const(2), // Require a directory.
                    W::I32Const(1), // Read access.
                    W::I32Const(RESULT),
                    W::Call(open),
                ])
                .chain(error_result(4, I32))
                .chain([
                    W::I32Const(RESULT),
                    W::I32Load(mem(4, 2)),
                    W::LocalTee(0),
                    W::I32Const(RESULT),
                    W::Call(read_directory),
                    W::LocalGet(0),
                    W::Call(close),
                ])
                .chain(error_result(4, I32))
                .chain([W::I32Const(RESULT), W::I32Load(mem(4, 2))]),
        ),
    );
    add(
        &[I32],
        Some(I32),
        body(
            [I32],
            [
                W::GlobalGet(ARENA),
                W::LocalSet(1),
                W::LocalGet(0),
                W::I32Const(RESULT),
                W::Call(read_entry),
                // Java copies the name before reading the next entry.
                W::LocalGet(1),
                W::GlobalSet(ARENA),
            ]
            .into_iter()
            .chain(error_result(4, I32))
            .chain([
                W::I32Const(RESULT),
                W::I32Load8U(mem(4, 0)), // option<directory-entry> discriminant.
                W::If(BlockType::Result(I32)),
                W::I32Const(RESULT),
                W::I32Load(mem(16, 2)),
                W::Else,
                W::I32Const(0),
                W::End,
            ]),
        ),
    );
    add(
        &[I32],
        Some(I32),
        body(
            [],
            [
                W::I32Const(RESULT),
                W::I32Load(mem(12, 2)), // directory-entry.name pointer.
                W::LocalGet(0),
                W::I32Add,
                W::I32Load8U(mem(0, 0)),
            ],
        ),
    );
    add(
        &[I32],
        None,
        body([], [W::LocalGet(0), W::Call(close_directory)]),
    );
    if let Some(query_at) = query_at {
        add(
            &[I32; 4],
            Some(I64),
            body(
                [],
                [
                    W::LocalGet(1),
                    W::I32Const(PATH_CAPACITY),
                    W::I32GtU,
                    W::If(BlockType::Empty),
                    W::I64Const(0),
                    W::Return,
                    W::End,
                ]
                .into_iter()
                .chain(checked_handle(base_descriptor, None, I64))
                .chain([
                    W::I32Const(BUFFER),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(query_at),
                ]),
            ),
        );
    }
    if let Some(map_file) = map_file {
        add(
            &[I32, I32, I64, I64, I32],
            Some(I64),
            body(
                [],
                checked_handle(find_descriptor, Some(0), I64).chain([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::LocalGet(4),
                    W::Call(map_file),
                ]),
            ),
        );
    }
    if let Some((transfer, standard)) = transfer {
        add(
            &[I32, I64, I32, I64, I32],
            Some(I64),
            channel::transfer(find_entry, transfer, standard, stat_size),
        );
    }
    add(
        &[I32],
        Some(I64),
        body(
            [],
            checked_handle(find_descriptor, Some(0), I64)
                .chain([W::I32Const(RESULT), W::Call(stat)])
                .chain(error_result(8, I64))
                .chain([W::I32Const(RESULT), W::I64Load(mem(24, 3))]),
        ),
    );
    if let Some((lock, unlock, _)) = locks {
        for (params, syscall) in [
            (&[I32, I32, I64, I64, I32][..], lock),
            (&[I32, I64, I64][..], unlock),
        ] {
            add(
                params,
                Some(I32),
                body(
                    [],
                    checked_handle(find_descriptor, Some(0), I32)
                        .chain((1..params.len() as u32).map(W::LocalGet))
                        .chain([W::Call(syscall)]),
                ),
            );
        }
    }
    if let Some((enable_direct, _)) = direct {
        add(
            &[I32; 2],
            Some(I32),
            body(
                [],
                checked_handle(find_descriptor, Some(0), I32)
                    .chain([W::LocalGet(1), W::Call(enable_direct)]),
            ),
        );
    }
    if let Some(copy_range) = copy_range {
        add(
            &[I32, I32, I64, I64, I32],
            Some(I64),
            channel::copy(find_entry, copy_range),
        );
    }
    if let Some(file_identity) = file_identity {
        add(
            &[I32],
            Some(I32),
            body(
                [],
                checked_handle(find_descriptor, Some(0), I32).chain([
                    W::I32Const(RESULT),
                    W::Call(file_identity),
                    W::I32Const(RESULT),
                    W::I32Load8U(mem(0, 0)),
                    W::I32Eqz,
                ]),
            ),
        );
        add(
            &[I32],
            Some(I64),
            body(
                [],
                [
                    W::I32Const(RESULT),
                    W::LocalGet(0),
                    W::I32Const(3),
                    W::I32Shl,
                    W::I32Add,
                    W::I64Load(mem(8, 3)),
                ],
            ),
        );
    }
    if duplicate {
        add(&[I32], Some(I32), descriptors::duplicate(find_entry));
    }

    exports_section.export(
        "cabi_realloc",
        ExportKind::Func,
        imports.len() + functions.len(),
    );
    functions.function(types.len());
    types.ty().function([I32; 4], [I32]);
    code.function(&memory::realloc(ARENA));
    world.push('}');
    let package = resolve
        .push_str("filesystem.wit", &world)
        .map_err(http_error)?;
    let world = resolve
        .select_world(&[package], Some("host"))
        .map_err(http_error)?;
    let metadata = wit_component::metadata::encode(
        &resolve,
        world,
        wit_component::StringEncoding::UTF8,
        None,
        false,
    )
    .map_err(http_error)?;
    let mut globals = GlobalSection::new();
    globals.global(
        GlobalType {
            val_type: I32,
            mutable: true,
            shared: false,
        },
        &ConstExpr::i32_const(ARENA_START),
    );
    descriptors::globals(&mut globals);
    let mut module = Module::new();
    module.section(&types).section(&imports).section(&functions);
    memory::growable(&mut module, &mut exports_section);
    module
        .section(&globals)
        .section(&exports_section)
        .section(&code)
        .section(&CustomSection {
            name: "component-type".into(),
            data: metadata.into(),
        });
    wit_component::ComponentEncoder::default()
        .module(&module.finish())
        .and_then(|encoder| encoder.validate(true).encode())
        .map_err(http_error)
}

fn seek(find_entry: u32, kind: u32, relative: bool) -> Function {
    let mut code = vec![
        W::LocalGet(0),
        W::Call(kind),
        W::I32Const(6),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::I64Const(-1),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::I32Const(0),
        W::Call(find_entry),
        W::LocalSet(2),
        W::LocalGet(1),
    ];
    if relative {
        code.extend([
            W::LocalGet(2),
            descriptors::get_open(),
            descriptors::get_position(),
            W::I64Add,
        ]);
    }
    code.extend([
        W::LocalTee(1),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
        W::I64Const(-1),
        W::Return,
        W::End,
        W::LocalGet(2),
        descriptors::get_open(),
        W::LocalGet(1),
        descriptors::set_position(),
        W::LocalGet(1),
    ]);
    body([descriptors::REF], code)
}

fn transfer_next(find_entry: u32, transfer: u32, append: Option<(u32, u32)>) -> Function {
    let entry = if append.is_some() { 3 } else { 2 };
    let position = entry + 1;
    let count = entry + 2;
    let mut code = vec![
        W::LocalGet(0),
        W::I32Const(0),
        W::Call(find_entry),
        W::LocalTee(entry),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(BAD_DESCRIPTOR),
        W::Return,
        W::End,
    ];
    if let Some((append, stat_size)) = append {
        code.extend([
            W::LocalGet(2),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(append),
            W::LocalTee(count),
            W::I32Const(0),
            W::I32GtS,
            W::If(BlockType::Empty),
            // The append stream reports success without returning an offset.
            // Refresh the position if stat succeeds, without retrying the write.
            W::LocalGet(0),
            W::Call(stat_size),
            W::LocalTee(position),
            W::I64Const(0),
            W::I64GeS,
            W::If(BlockType::Empty),
            W::LocalGet(entry),
            descriptors::get_open(),
            W::LocalGet(position),
            descriptors::set_position(),
            W::End,
            W::End,
            W::LocalGet(count),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(entry),
        descriptors::get_open(),
        descriptors::get_position(),
        W::LocalTee(position),
        W::Call(transfer),
        W::LocalTee(count),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(entry),
        descriptors::get_open(),
        W::LocalGet(position),
        W::LocalGet(count),
        W::I64ExtendI32U,
        W::I64Add,
        descriptors::set_position(),
        W::End,
        W::LocalGet(count),
    ]);
    body([descriptors::REF, ValType::I64, ValType::I32], code)
}

fn lookup_base(find_descriptor: u32) -> Function {
    // Negative path-base tokens name entries in the current preopens list.
    // They can never be used for operations on owned descriptors.
    body(
        [],
        [
            W::LocalGet(0),
            W::I32Const(0),
            W::I32GeS,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::I32Const(0),
            W::Call(find_descriptor),
            W::Return,
            W::End,
            W::LocalGet(0),
            W::I32Const(-1),
            W::I32Xor,
            W::LocalTee(0),
            W::I32Const(PREOPENS),
            W::I32Load(mem(4, 2)),
            W::I32GeU,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
        ]
        .into_iter()
        .chain(entry(0))
        .chain([W::I32Load(mem(0, 2))]),
    )
}

fn checked_handle(
    lookup: u32,
    take: Option<i32>,
    result: ValType,
) -> impl Iterator<Item = W<'static>> {
    checked_handle_at(lookup, take, result, 0)
}

fn checked_handle_at(
    lookup: u32,
    take: Option<i32>,
    result: ValType,
    local: u32,
) -> impl Iterator<Item = W<'static>> {
    [W::LocalGet(local)]
        .into_iter()
        .chain(take.map(W::I32Const))
        .chain([
            W::Call(lookup),
            W::LocalTee(local),
            W::I32Const(-1),
            W::I32Eq,
            W::If(BlockType::Empty),
            if result == ValType::I64 {
                W::I64Const(i64::from(BAD_DESCRIPTOR))
            } else {
                W::I32Const(BAD_DESCRIPTOR)
            },
            W::Return,
            W::End,
            W::LocalGet(local),
        ])
}

fn entry(index: u32) -> [W<'static>; 6] {
    [
        W::I32Const(PREOPENS),
        W::I32Load(mem(0, 2)),
        W::LocalGet(index),
        W::I32Const(12),
        W::I32Mul,
        W::I32Add,
    ]
}

fn error_result(payload: u64, result: ValType) -> impl Iterator<Item = W<'static>> {
    [
        W::I32Const(RESULT),
        W::I32Load8U(mem(0, 0)),
        W::If(BlockType::Empty),
        W::I32Const(-2),
        W::I32Const(RESULT),
        W::I32Load8U(mem(payload, 0)),
        W::I32Sub,
    ]
    .into_iter()
    .chain((result == ValType::I64).then_some(W::I64ExtendI32S))
    .chain([W::Return, W::End])
}

fn body(
    locals: impl IntoIterator<Item = ValType>,
    instructions: impl IntoIterator<Item = W<'static>>,
) -> Function {
    let mut function = Function::new_with_locals_types(locals);
    for instruction in instructions.into_iter().chain([W::End]) {
        function.instruction(&instruction);
    }
    function
}

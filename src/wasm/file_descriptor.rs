//! Native bindings for OpenJDK file descriptor ownership and synchronization.

use wasm_encoder::{ComponentBuilder, ComponentTypeRef, PrimitiveValType};

use super::component;

pub(super) const MODULE: &str = "unjw:runtime/file-descriptor";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Host {
    Close,
    Sync,
    Directories,
    DirectoryHandle,
    DirectoryNameLength,
    DirectoryNameByte,
    ReleaseDirectories,
    StageByte,
    OpenAt,
    UnlinkAt,
    Kind,
    Size,
    SeekRelative,
    ReadNext,
    ReadByte,
    WriteNext,
    SeekAbsolute,
    SetSize,
    SyncData,
    StatAt,
    PathSize,
    PathModified,
    ReadLinkAt,
    LinkByte,
    MkdirAt,
    RmdirAt,
    RenameAt,
    SetPathModified,
    OpenDirectoryAt,
    ReadDirectoryEntry,
    DirectoryEntryByte,
    CloseDirectory,
    UnixQueryAt,
    Map,
    ChannelTransfer,
    ChannelSize,
    FileLock,
    FileUnlock,
    ChannelDirect,
    ChannelCopy,
    FileIdentity,
    FileIdentityWord,
    Duplicate,
}

impl Host {
    pub const ALL: [Self; 43] = [
        Self::Close,
        Self::Sync,
        Self::Directories,
        Self::DirectoryHandle,
        Self::DirectoryNameLength,
        Self::DirectoryNameByte,
        Self::ReleaseDirectories,
        Self::StageByte,
        Self::OpenAt,
        Self::UnlinkAt,
        Self::Kind,
        Self::Size,
        Self::SeekRelative,
        Self::ReadNext,
        Self::ReadByte,
        Self::WriteNext,
        Self::SeekAbsolute,
        Self::SetSize,
        Self::SyncData,
        Self::StatAt,
        Self::PathSize,
        Self::PathModified,
        Self::ReadLinkAt,
        Self::LinkByte,
        Self::MkdirAt,
        Self::RmdirAt,
        Self::RenameAt,
        Self::SetPathModified,
        Self::OpenDirectoryAt,
        Self::ReadDirectoryEntry,
        Self::DirectoryEntryByte,
        Self::CloseDirectory,
        Self::UnixQueryAt,
        Self::Map,
        Self::ChannelTransfer,
        Self::ChannelSize,
        Self::FileLock,
        Self::FileUnlock,
        Self::ChannelDirect,
        Self::ChannelCopy,
        Self::FileIdentity,
        Self::FileIdentityWord,
        Self::Duplicate,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Close => "unjw-fs-descriptor-close",
            Self::Sync => "unjw-fs-descriptor-sync",
            Self::Directories => "unjw-fs-directories",
            Self::DirectoryHandle => "unjw-fs-directory-handle",
            Self::DirectoryNameLength => "unjw-fs-directory-name-length",
            Self::DirectoryNameByte => "unjw-fs-directory-name-byte",
            Self::ReleaseDirectories => "unjw-fs-release-directories",
            Self::StageByte => "unjw-fs-stage-byte",
            Self::OpenAt => "unjw-fs-open-file",
            Self::UnlinkAt => "unjw-fs-unlink-at",
            Self::Kind => "unjw-fs-descriptor-kind",
            Self::Size => "unjw-fs-stat-size",
            Self::SeekRelative => "unjw-fs-seek-relative",
            Self::ReadNext => "unjw-fs-read-next",
            Self::ReadByte => "unjw-fs-read-byte",
            Self::WriteNext => "unjw-fs-write-next",
            Self::SeekAbsolute => "unjw-fs-seek-absolute",
            Self::SetSize => "unjw-fs-set-size",
            Self::SyncData => "unjw-fs-descriptor-sync-data",
            Self::StatAt => "unjw-fs-stat-at",
            Self::PathSize => "unjw-fs-path-size",
            Self::PathModified => "unjw-fs-path-modified",
            Self::ReadLinkAt => "unjw-fs-read-link-at",
            Self::LinkByte => "unjw-fs-link-byte",
            Self::MkdirAt => "unjw-fs-mkdir-at",
            Self::RmdirAt => "unjw-fs-rmdir-at",
            Self::RenameAt => "unjw-fs-rename-at",
            Self::SetPathModified => "unjw-fs-set-path-modified",
            Self::OpenDirectoryAt => "unjw-fs-open-directory-at",
            Self::ReadDirectoryEntry => "unjw-fs-read-directory-entry",
            Self::DirectoryEntryByte => "unjw-fs-directory-entry-byte",
            Self::CloseDirectory => "unjw-fs-close-directory",
            Self::UnixQueryAt => "unjw-fs-unix-query-at",
            Self::Map => "unjw-fs-map",
            Self::ChannelTransfer => "unjw-fs-channel-transfer",
            Self::ChannelSize => "unjw-fs-channel-size",
            Self::FileLock => "unjw-fs-lock",
            Self::FileUnlock => "unjw-fs-unlock",
            Self::ChannelDirect => "unjw-fs-channel-direct",
            Self::ChannelCopy => "unjw-fs-channel-copy",
            Self::FileIdentity => "unjw-fs-file-identity",
            Self::FileIdentityWord => "unjw-fs-file-identity-word",
            Self::Duplicate => "unjw-fs-duplicate",
        }
    }

    fn signature(self) -> (&'static [PrimitiveValType], Option<PrimitiveValType>) {
        use PrimitiveValType::{S32 as Int, S64 as Long};
        match self {
            Self::Directories => (&[], Some(Int)),
            Self::ReleaseDirectories => (&[], None),
            Self::StageByte => (&[Int; 2], None),
            Self::CloseDirectory => (&[Int], None),
            Self::DirectoryNameByte
            | Self::UnlinkAt
            | Self::ReadNext
            | Self::ReadLinkAt
            | Self::MkdirAt
            | Self::RmdirAt
            | Self::OpenDirectoryAt => (&[Int; 2], Some(Int)),
            Self::OpenAt => (&[Int; 6], Some(Int)),
            Self::RenameAt => (&[Int; 4], Some(Int)),
            Self::UnixQueryAt => (&[Int; 4], Some(Long)),
            Self::SetPathModified => (&[Int, Int, Long], Some(Int)),
            Self::WriteNext | Self::StatAt => (&[Int; 3], Some(Int)),
            Self::PathSize | Self::PathModified => (&[], Some(Long)),
            Self::Size => (&[Int], Some(Long)),
            Self::SeekRelative | Self::SeekAbsolute => (&[Int, Long], Some(Long)),
            Self::SetSize => (&[Int, Long], Some(Int)),
            Self::Map => (&[Int, Int, Long, Long, Int], Some(Long)),
            Self::ChannelTransfer => (&[Int, Long, Int, Long, Int], Some(Long)),
            Self::ChannelSize => (&[Int], Some(Long)),
            Self::FileLock => (&[Int, Int, Long, Long, Int], Some(Int)),
            Self::FileUnlock => (&[Int, Long, Long], Some(Int)),
            Self::ChannelDirect => (&[Int; 2], Some(Int)),
            Self::ChannelCopy => (&[Int, Int, Long, Long, Int], Some(Long)),
            Self::FileIdentityWord => (&[Int], Some(Long)),
            _ => (&[Int], Some(Int)),
        }
    }

    pub fn component_import(self, builder: &mut ComponentBuilder) -> u32 {
        let (ty, mut signature) = builder.type_function(None);
        let (params, result) = self.signature();
        component::encode_signature(&mut signature, params, result);
        let function = builder.import(self.name(), ComponentTypeRef::Func(ty));
        builder.lower_func(None, function, [])
    }
}

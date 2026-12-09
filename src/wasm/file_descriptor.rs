//! Native bindings for OpenJDK file descriptor ownership and synchronization.

use wasm_encoder::{ComponentBuilder, ComponentTypeRef, PrimitiveValType};

use super::component;

pub(super) const MODULE: &str = "javawc:runtime/file-descriptor";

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
            Self::Close => "javawc-fs-descriptor-close",
            Self::Sync => "javawc-fs-descriptor-sync",
            Self::Directories => "javawc-fs-directories",
            Self::DirectoryHandle => "javawc-fs-directory-handle",
            Self::DirectoryNameLength => "javawc-fs-directory-name-length",
            Self::DirectoryNameByte => "javawc-fs-directory-name-byte",
            Self::ReleaseDirectories => "javawc-fs-release-directories",
            Self::StageByte => "javawc-fs-stage-byte",
            Self::OpenAt => "javawc-fs-open-file",
            Self::UnlinkAt => "javawc-fs-unlink-at",
            Self::Kind => "javawc-fs-descriptor-kind",
            Self::Size => "javawc-fs-stat-size",
            Self::SeekRelative => "javawc-fs-seek-relative",
            Self::ReadNext => "javawc-fs-read-next",
            Self::ReadByte => "javawc-fs-read-byte",
            Self::WriteNext => "javawc-fs-write-next",
            Self::SeekAbsolute => "javawc-fs-seek-absolute",
            Self::SetSize => "javawc-fs-set-size",
            Self::SyncData => "javawc-fs-descriptor-sync-data",
            Self::StatAt => "javawc-fs-stat-at",
            Self::PathSize => "javawc-fs-path-size",
            Self::PathModified => "javawc-fs-path-modified",
            Self::ReadLinkAt => "javawc-fs-read-link-at",
            Self::LinkByte => "javawc-fs-link-byte",
            Self::MkdirAt => "javawc-fs-mkdir-at",
            Self::RmdirAt => "javawc-fs-rmdir-at",
            Self::RenameAt => "javawc-fs-rename-at",
            Self::SetPathModified => "javawc-fs-set-path-modified",
            Self::OpenDirectoryAt => "javawc-fs-open-directory-at",
            Self::ReadDirectoryEntry => "javawc-fs-read-directory-entry",
            Self::DirectoryEntryByte => "javawc-fs-directory-entry-byte",
            Self::CloseDirectory => "javawc-fs-close-directory",
            Self::UnixQueryAt => "javawc-fs-unix-query-at",
            Self::Map => "javawc-fs-map",
            Self::ChannelTransfer => "javawc-fs-channel-transfer",
            Self::ChannelSize => "javawc-fs-channel-size",
            Self::FileLock => "javawc-fs-lock",
            Self::FileUnlock => "javawc-fs-unlock",
            Self::ChannelDirect => "javawc-fs-channel-direct",
            Self::ChannelCopy => "javawc-fs-channel-copy",
            Self::FileIdentity => "javawc-fs-file-identity",
            Self::FileIdentityWord => "javawc-fs-file-identity-word",
            Self::Duplicate => "javawc-fs-duplicate",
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

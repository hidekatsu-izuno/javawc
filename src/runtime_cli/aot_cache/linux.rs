//! Private, atomically published cache files for Linux's executable mmap.

use std::{
    env,
    fmt::Write as _,
    fs::{self, DirBuilder, File, Permissions},
    hash::{Hash, Hasher},
    io::{self, Write},
    os::{
        fd::{AsRawFd, OwnedFd},
        unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt},
    },
    path::{Path, PathBuf},
};

use openssl::sha::Sha256;
use rustix::fs::{Mode, OFlags, StatVfsMountFlags, fstatvfs, open, openat};
use wasmtime::{Engine, Result};

const CACHE_DIRECTORY: &str = "JAVAWC_AOT_CACHE_DIR";

pub(super) struct Directory {
    handle: OwnedFd,
    uid: u32,
}

impl Directory {
    pub(super) fn open(mounts: &[(PathBuf, String)]) -> Option<Self> {
        // SAFETY: geteuid has no arguments or caller preconditions.
        let uid = unsafe { libc::geteuid() };
        let mounts = mounts
            .iter()
            .map(|(host, _)| host.canonicalize())
            .collect::<io::Result<Vec<_>>>()
            .ok()?;
        if let Some(override_path) = env::var_os(CACHE_DIRECTORY).filter(|path| !path.is_empty()) {
            return Self::open_private(Path::new(&override_path), uid, &mounts).ok();
        }
        let standard = env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| env::home_dir().map(|home| home.join(".cache")));
        if let Some(base) = standard
            && let Ok(directory) = Self::open_private(&base.join("javawc/aot"), uid, &mounts)
        {
            return Some(directory);
        }
        Self::open_private(
            &env::temp_dir().join(format!("javawc-aot-{uid}")),
            uid,
            &mounts,
        )
        .ok()
    }

    fn open_private(path: &Path, uid: u32, mounts: &[PathBuf]) -> io::Result<Self> {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            fs::create_dir_all(parent)?;
        }
        match DirBuilder::new().mode(0o700).create(path) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
            _ => {}
        }
        let handle = open(
            path,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::DIRECTORY,
            Mode::empty(),
        )?;
        let info = rustix::fs::fstat(&handle)?;
        let path = fs::read_link(descriptor_path(&handle))?;
        if info.st_uid != uid
            || info.st_mode & 0o077 != 0
            || mounts
                .iter()
                .any(|mount| mount.starts_with(&path) || path.starts_with(mount))
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if fstatvfs(&handle)?
            .f_flag
            .contains(StatVfsMountFlags::NOEXEC)
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(Self { handle, uid })
    }

    pub(super) fn load<T>(
        &self,
        engine: &Engine,
        wasm: &[u8],
        kind: &[u8],
        compile: impl FnOnce() -> Result<Vec<u8>>,
        map: impl Fn(File) -> Result<T>,
        load: impl FnOnce(&[u8]) -> Result<T>,
    ) -> Result<T> {
        let key = key(engine, wasm, kind);
        if let Ok(file) = self.read(&key)
            && let Ok(module) = map(file)
        {
            return Ok(module);
        }
        let compiled = compile()?;
        if let Ok(file) = self.publish(&key, &compiled)
            && let Ok(module) = map(file)
        {
            return Ok(module);
        }
        load(&compiled)
    }

    fn read(&self, key: &str) -> io::Result<File> {
        let file = File::from(openat(
            &self.handle,
            key,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
            Mode::empty(),
        )?);
        let info = file.metadata()?;
        if !info.is_file()
            || info.uid() != self.uid
            || info.mode() & 0o7777 != 0o400
            || info.nlink() != 1
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(file)
    }

    fn publish(&self, key: &str, contents: &[u8]) -> io::Result<File> {
        let directory = descriptor_path(&self.handle);
        let mut pending = tempfile::Builder::new()
            .prefix(".staged-")
            .tempfile_in(&directory)?;
        pending.write_all(contents)?;
        pending
            .as_file()
            .set_permissions(Permissions::from_mode(0o400))?;
        pending.as_file().sync_all()?;
        // Replace the directory entry with a new inode, so existing mappings
        // are never truncated or otherwise modified by a concurrent writer.
        pending.persist(directory.join(key))?;
        self.read(key)
    }
}

pub(super) fn descriptor_path(file: &impl AsRawFd) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", file.as_raw_fd()))
}

fn key(engine: &Engine, wasm: &[u8], kind: &[u8]) -> String {
    let mut hash = CacheHash(Sha256::new());
    b"javawc-aot-v1".hash(&mut hash);
    env!("CARGO_PKG_VERSION").hash(&mut hash);
    kind.hash(&mut hash);
    engine.precompile_compatibility_hash().hash(&mut hash);
    hash.write(wasm);
    let mut name = String::with_capacity(70);
    for byte in hash.0.finish() {
        write!(&mut name, "{byte:02x}").expect("writing to a String");
    }
    name.push_str(".cwasm");
    name
}

struct CacheHash(Sha256);

impl Hasher for CacheHash {
    fn finish(&self) -> u64 {
        u64::from_be_bytes(self.0.clone().finish()[..8].try_into().unwrap())
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reuses_mapped_modules_and_components() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("cache");
        let cache = super::super::Cache {
            directory: Directory::open_private(
                &directory,
                root.path().metadata().unwrap().uid(),
                &[],
            )
            .unwrap(),
        };
        let engine = Engine::default();
        let module = wasm_encoder::Module::new().finish();
        let component = wasm_encoder::Component::new().finish();

        let mut stored = Vec::new();
        for _ in 0..2 {
            super::super::module(&engine, &module, Some(&cache)).unwrap();
            super::super::component(&engine, &component, Some(&cache)).unwrap();
            let cache_entries: Vec<_> = [
                key(&engine, &module, b"module"),
                key(&engine, &component, b"component"),
            ]
            .iter()
            .map(|name| {
                cache
                    .directory
                    .read(name)
                    .unwrap()
                    .metadata()
                    .unwrap()
                    .ino()
            })
            .collect();
            if stored.is_empty() {
                stored = cache_entries;
            } else {
                assert_eq!(stored, cache_entries);
            }
        }
        assert_eq!(fs::read_dir(directory).unwrap().count(), 2);
    }

    #[test]
    fn rejects_guest_mounts_and_symlinks() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("cache");
        let uid = root.path().metadata().unwrap().uid();
        let canonical_root = root.path().canonicalize().unwrap();
        assert!(
            Directory::open_private(&directory, uid, std::slice::from_ref(&canonical_root))
                .is_err()
        );
        let cache = Directory::open_private(&directory, uid, &[]).unwrap();
        let outside = root.path().join("outside");
        fs::write(&outside, b"outside").unwrap();
        let key = "entry.cwasm";
        std::os::unix::fs::symlink(&outside, directory.join(key)).unwrap();
        assert!(cache.read(key).is_err());
        let mut entry = cache.publish(key, b"cached").unwrap();
        let mut contents = Vec::new();
        io::Read::read_to_end(&mut entry, &mut contents).unwrap();
        assert_eq!(contents, b"cached");
        assert_eq!(fs::read(outside).unwrap(), b"outside");
    }
}

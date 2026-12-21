//! Standard settings are internal API inputs, never new WASI preopens.
use super::{ErrorCode, Location, Runtime, read_chunks};
use crate::runtime_cli::unix_filesystem::open::resolve_mount_entry;
#[cfg(any(unix, windows))]
use std::path::PathBuf;

pub(in crate::runtime_cli::archive) enum Configuration<'a> {
    Guest(&'a [u16]),
    Logging,
    Network,
    Xml,
}

impl Configuration<'_> {
    pub(super) fn chunks(
        self,
        runtime: &Runtime,
        release: i32,
        consume: impl FnMut(Vec<u8>),
    ) -> Result<(), ErrorCode> {
        let name = match self {
            Self::Guest(path) => {
                let location =
                    Location::resolve(runtime, path, release).ok_or(ErrorCode::Access)?;
                return read_chunks(location, consume);
            }
            Self::Logging => "logging.properties",
            Self::Network => "net.properties",
            Self::Xml => "jaxp.properties",
        };
        let key = format!("{}java.home", javawc::wasm::SYSTEM_PROPERTY_ENV_PREFIX);
        let explicit = runtime.environment.get(&key);
        let home = explicit.map_or(javawc::java::properties::GUEST_JAVA_HOME, String::as_str);
        if home.is_empty() {
            return Err(ErrorCode::NoEntry);
        }
        let dir = if release == 8 { "lib" } else { "conf" };
        let path = format!("{home}/{dir}/{name}");
        if explicit.is_some() {
            let path: Vec<_> = path.encode_utf16().collect();
            let location = Location::resolve(runtime, &path, release).ok_or(ErrorCode::NoEntry)?;
            return read_chunks(location, consume);
        }
        // The CLI mounts / by default. Do not mistake a virtual account
        // name for a real user's home under that catch-all mount.
        if let Ok((prefix, dir, suffix)) = resolve_mount_entry(&runtime.mounts, path.as_bytes())
            && !prefix.is_empty()
        {
            let location = Location {
                dir: dir.clone(),
                path: String::from_utf8(suffix.to_vec()).map_err(|_| ErrorCode::Access)?,
            };
            return read_chunks(location, consume);
        }
        #[cfg(any(unix, windows))]
        if let Some(base) = &runtime.configuration_base {
            return user_file(base, dir, name, consume).map_err(|err| match err.kind() {
                std::io::ErrorKind::NotFound => ErrorCode::NoEntry,
                _ => ErrorCode::Access,
            });
        }
        Err(ErrorCode::NoEntry)
    }
}

#[cfg(any(unix, windows))]
pub(in crate::runtime_cli::archive) fn configuration_base() -> Option<PathBuf> {
    let absolute = |key| {
        std::env::var_os(key)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    if cfg!(windows) {
        absolute("APPDATA")
    } else if cfg!(target_os = "macos") {
        Some(absolute("HOME")?.join("Library/Application Support"))
    } else {
        absolute("XDG_CONFIG_HOME").or_else(|| Some(absolute("HOME")?.join(".config")))
    }
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::open_user_file;

#[cfg(unix)]
fn open_user_file(base: &std::path::Path, dir: &str, name: &str) -> std::io::Result<std::fs::File> {
    use rustix::fs::{Mode, OFlags, open, openat};
    use std::io::{Error, ErrorKind};
    use std::os::unix::fs::MetadataExt;

    // Resolve each fixed component against its open parent, never a path
    // supplied by Java. Do not block on pipes or accept linked files.
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let directory = flags | OFlags::DIRECTORY;
    let base = open(base, directory, Mode::empty())?;
    let root = openat(&base, "javawc", directory, Mode::empty())?;
    let parent = openat(&root, dir, directory, Mode::empty())?;
    let file = std::fs::File::from(openat(&parent, name, flags, Mode::empty())?);
    let meta = file.metadata()?;
    if !meta.is_file() || meta.nlink() != 1 {
        return Err(Error::from(ErrorKind::PermissionDenied));
    }
    Ok(file)
}

#[cfg(any(unix, windows))]
fn user_file(
    base: &std::path::Path,
    dir: &str,
    name: &str,
    mut consume: impl FnMut(Vec<u8>),
) -> std::io::Result<()> {
    use std::io::Read;
    let mut file = open_user_file(base, dir, name)?;
    let mut buf = [0; 16384];
    loop {
        let count = file.read(&mut buf)?;
        if count == 0 {
            return Ok(());
        }
        consume(buf[..count].to_vec());
    }
}

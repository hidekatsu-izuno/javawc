//! Guest MIME configuration is cached per runtime. The public system table
//! is the only configuration read directly from the host.

use super::Runtime;
use crate::runtime_cli::archive::structured::Encoding;

use std::{collections::HashMap, sync::OnceLock};

const FALLBACK: &str = "
text/plain txt text
text/html htm html
application/json json
application/xml xml
text/css css
text/javascript js mjs
application/pdf pdf
image/png png
image/jpeg jpg jpeg
image/gif gif
image/svg+xml svg
application/java-archive jar
application/zip zip
application/gzip gz
application/wasm wasm
";

type Types = HashMap<String, String>;

fn parse(table: &str) -> Types {
    let mut types = Types::new();
    let mut entry = String::new();
    for line in table.lines() {
        if let Some(prefix) = line.strip_suffix('\\') {
            entry.push_str(prefix);
            continue;
        }
        entry.push_str(line);
        parse_entry(&entry, &mut types);
        entry.clear();
    }
    parse_entry(&entry, &mut types);
    types
}

fn parse_entry(entry: &str, types: &mut Types) {
    let entry = entry.split('#').next().unwrap_or_default().trim();
    if entry.contains('=') {
        // Netscape style entries accept quoted and unquoted attribute values.
        if let (Some(mime), Some(exts)) = (attribute(entry, "type="), attribute(entry, "exts=")) {
            register(
                types,
                mime,
                exts.split(|c: char| c.is_ascii_punctuation() || c.is_ascii_whitespace()),
            );
        }
    } else {
        let mut fields = entry.split_ascii_whitespace();
        if let Some(mime) = fields.next() {
            register(types, mime, fields);
        }
    }
}

fn attribute<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = line;
    while !rest.is_empty() {
        let value = rest.strip_prefix(key);
        let start = rest.split_once('=')?.1;
        let (token, tail) = if let Some(quoted) = start.strip_prefix('"') {
            quoted.split_once('"')?
        } else {
            start.split_once(char::is_whitespace).unwrap_or((start, ""))
        };
        if value.is_some() {
            return Some(token);
        }
        rest = tail.trim_start();
    }
    None
}

fn register<'a>(types: &mut Types, mime: &str, extensions: impl Iterator<Item = &'a str>) {
    let Some((major, minor)) = mime.split_once('/') else {
        return;
    };
    let valid = |token: &str| {
        !token.is_empty()
            && token
                .bytes()
                .all(|c| c.is_ascii_graphic() && !b"()<>@,;:\\\"/[]?=".contains(&c))
    };
    if !valid(major) || !valid(minor) {
        return;
    }
    for extension in extensions.filter(|ext| !ext.is_empty()) {
        types
            .entry(extension.to_owned())
            .or_insert_with(|| mime.to_ascii_lowercase());
    }
}

fn user_types(runtime: &Runtime, release: i32) -> Option<Types> {
    // Java 8 consults the mutable property; newer JDKs use the startup value.
    let home = if release == 8 {
        runtime.properties.get("user.home")?
    } else {
        runtime.environment.get(&format!(
            "{}user.home",
            javawc::wasm::SYSTEM_PROPERTY_ENV_PREFIX
        ))?
    };
    let mut path: Vec<u16> = home.encode_utf16().collect();
    if !path.is_empty() && path.last() != Some(&super::SEPARATOR) {
        path.push(super::SEPARATOR);
    }
    path.extend(".mime.types".encode_utf16());
    // This path comes from guest properties. Always resolve through WASI,
    // even when user.home happens to be an absolute host path.
    let bytes = super::super::read_bytes(runtime, &path, release).ok()?;
    let charset = runtime.startup_charset.unwrap_or(Encoding::Utf8);
    Some(parse(&charset.decode_strict(&bytes)?))
}

fn find<'a>(types: &'a Types, mut extension: &str) -> Option<&'a str> {
    while !extension.is_empty() {
        if let Some(mime) = types.get(extension) {
            return Some(mime);
        }
        extension = extension.split_once('.')?.1;
    }
    None
}

pub(super) fn lookup<'a>(runtime: &'a Runtime, name: &str, release: i32) -> Option<&'a str> {
    let extension = name.split_once('.')?.1;
    if extension.is_empty() {
        return None;
    }
    let user = runtime
        .user_mime_types
        .get_or_init(|| user_types(runtime, release).unwrap_or_default());
    // Search every suffix in the user's table before consulting the system.
    if let Some(mime) = find(user, extension) {
        return Some(mime);
    }
    static SYSTEM: OnceLock<Types> = OnceLock::new();
    let table = SYSTEM.get_or_init(|| {
        let config = std::fs::read_to_string("/etc/mime.types").unwrap_or_default();
        let mut types = parse(&config);
        for (key, value) in parse(FALLBACK) {
            types.entry(key).or_insert(value);
        }
        types
    });
    find(table, extension)
}

// Java 8 on Linux tries the desktop MIME database before MIME tables. Only pass the
// basename and bytes to GIO. It must never open a guest path on the host.
#[cfg(target_os = "linux")]
pub(super) fn sniff(runtime: &Runtime, path: &[u16], name: &str) -> Option<String> {
    use crate::runtime_cli::unix_filesystem::open::pin_path;
    use rustix::{
        fs::{FileType, fstat},
        io::Errno,
    };
    use std::{fs::File, io::Read, os::fd::AsRawFd};

    let gio = gio::api()?;
    let location = super::Location::resolve(runtime, path, 8)?;
    let dir = &location.dir.dir;
    let relative = location.path.as_bytes();
    let fd = match pin_path(dir, relative, true) {
        Ok(fd) => fd,
        Err(Errno::NOENT) => {
            let link = pin_path(dir, relative, false).ok()?;
            return (FileType::from_raw_mode(fstat(link).ok()?.st_mode) == FileType::Symlink)
                .then(|| "inode/symlink".to_owned());
        }
        Err(_) => return None,
    };
    let stat = fstat(&fd).ok()?;
    match FileType::from_raw_mode(stat.st_mode) {
        FileType::Directory => return Some("inode/directory".to_owned()),
        FileType::RegularFile if stat.st_size == 0 => {
            return Some("application/x-zerosize".to_owned());
        }
        FileType::RegularFile => {}
        // Never block on a pipe or consume data from a device.
        _ => return None,
    }
    let name = std::ffi::CString::new(name).ok()?;
    if let Some(known) = gio.guess(&name, None) {
        return Some(known);
    }
    // Reopen the pinned regular file, even if the guest replaces its path.
    let file = File::open(format!("/proc/self/fd/{}", fd.as_raw_fd())).ok()?;
    let mut data = Vec::new();
    file.take(16 * 1024).read_to_end(&mut data).ok()?;
    gio.guess(&name, Some(&data))
}

#[cfg(target_os = "linux")]
mod gio {
    use std::{
        ffi::{CStr, c_char, c_int, c_void},
        ptr,
        sync::OnceLock,
    };

    type Guess = unsafe extern "C" fn(*const c_char, *const u8, usize, *mut c_int) -> *mut c_char;
    type Free = unsafe extern "C" fn(*mut c_void);
    pub(super) struct Api {
        guess: Guess,
        free: Free,
    }

    pub(super) fn api() -> Option<&'static Api> {
        static API: OnceLock<Option<Api>> = OnceLock::new();
        // SAFETY: Resolve the documented GIO and GLib C signatures together.
        // Keep the handle open for the lifetime of the cached function pointers.
        API.get_or_init(|| unsafe {
            let handle = libc::dlopen(
                c"libgio-2.0.so.0".as_ptr(),
                libc::RTLD_LOCAL | libc::RTLD_NOW,
            );
            if handle.is_null() {
                return None;
            }
            let guess = libc::dlsym(handle, c"g_content_type_guess".as_ptr());
            let free = libc::dlsym(handle, c"g_free".as_ptr());
            if guess.is_null() || free.is_null() {
                libc::dlclose(handle);
                return None;
            }
            Some(Api {
                guess: std::mem::transmute::<*mut c_void, Guess>(guess),
                free: std::mem::transmute::<*mut c_void, Free>(free),
            })
        })
        .as_ref()
    }

    impl Api {
        pub(super) fn guess(&self, name: &CStr, data: Option<&[u8]>) -> Option<String> {
            let (bytes, len) = data.map_or((ptr::null(), 0), |d| (d.as_ptr(), d.len()));
            let mut uncertain = 0;
            // SAFETY: GIO borrows both inputs for this call and returns an owned
            // NUL-terminated string, released with GLib after copying.
            unsafe {
                let result = (self.guess)(name.as_ptr(), bytes, len, &mut uncertain);
                if result.is_null() {
                    return None;
                }
                let mime = if data.is_none() && uncertain != 0 {
                    None
                } else {
                    CStr::from_ptr(result).to_str().ok().map(str::to_owned)
                };
                (self.free)(result.cast());
                mime
            }
        }
    }
}

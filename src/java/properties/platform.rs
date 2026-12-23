//! Platform identity shared by archive launchers and Java system properties.

use std::sync::LazyLock;

pub(super) fn system_name() -> String {
    unix_identity().as_ref().map_or_else(
        || {
            if cfg!(windows) {
                "Windows".into()
            } else {
                std::env::consts::OS.into()
            }
        },
        |(name, _)| {
            if cfg!(target_os = "macos") {
                "Mac OS X".into()
            } else {
                name.clone()
            }
        },
    )
}

pub(super) fn architecture() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "x86" if !cfg!(windows) => "i386",
        arch => arch,
    }
}

pub(super) fn system_version() -> String {
    unix_identity()
        .as_ref()
        .map_or(String::new(), |(_, version)| version.clone())
}

fn unix_identity() -> &'static Option<(String, String)> {
    static IDENTITY: LazyLock<Option<(String, String)>> = LazyLock::new(|| {
        #[cfg(unix)]
        {
            use std::{ffi::CStr, mem::MaybeUninit};

            let mut address = MaybeUninit::<libc::utsname>::uninit();
            // SAFETY: address is writable and the return value guards initialization.
            if unsafe { libc::uname(address.as_mut_ptr()) } == 0 {
                // SAFETY: uname succeeded and initialized this structure.
                let address = unsafe { address.assume_init() };
                let decode = |value: &[libc::c_char]| {
                    Some(CStr::from_bytes_until_nul(bytemuck::cast_slice(value))
                        .ok()?
                        .to_string_lossy()
                        .into_owned())
                };
                return Some((decode(&address.sysname)?, decode(&address.release)?));
            }
        }
        None
    });
    &IDENTITY
}

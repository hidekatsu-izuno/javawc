//! Virtual classfile inputs for the standard Java file manager.

use anyhow::Result;

use super::{
    super::{JavaVersion, platform::system_modules},
    emit::{write_platform_class, write_platform_module},
};

pub fn modules(release: JavaVersion) -> impl Iterator<Item = &'static str> {
    system_modules(release.release())
        .into_iter()
        .flat_map(|modules| modules.descriptors.keys().copied())
}

pub fn classes(release: JavaVersion, module: &str) -> impl Iterator<Item = &'static str> {
    crate::wasm::platform_class_names(release.release(), module)
}

pub fn read(release: JavaVersion, module: &str, name: &str) -> Result<Option<Vec<u8>>> {
    let release = release.release();
    if name == "module-info" {
        return system_modules(release)
            .and_then(|modules| modules.descriptors.get(module))
            .map(|descriptor| write_platform_module(descriptor, release))
            .transpose();
    }
    crate::wasm::platform_class(release, module, name)
        .map(|class| write_platform_class(class, release))
        .transpose()
}

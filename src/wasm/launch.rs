//! Java launch entry points and their command-line arguments.

pub(super) mod component;

pub(super) const REALLOC: &str = "cabi_realloc";

fn core_entry(name: &str) -> String {
    format!("javawc.command#{name}")
}

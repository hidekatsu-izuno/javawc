//! Runtime bindings for shared signed-JAR verification.

pub(super) use javawc::java::jar_signing::{Error, Plan, Reader};

mod stream;
mod view;

pub(super) use stream::link as link_stream;
pub(super) use view::chains;

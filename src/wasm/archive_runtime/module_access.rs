//! Resolved module visibility shared by the application and its dynamically compiled classes.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub const SECTION: &str = "javawc.module-access";
pub const READABILITY_SECTION: &str = "javawc.module-readability";
pub const MODULE_NAME: usize = 0;
pub const MODULE_LOADER: usize = 1;
pub const MODULE_ID: usize = 2;

pub type Catalogue = BTreeMap<String, BTreeMap<String, Package>>;
pub type Readability = BTreeMap<String, Targets>;

#[derive(Default, Deserialize, Serialize)]
pub struct Package {
    pub exports: Targets,
    pub opens: Targets,
}

#[derive(Default, Deserialize, Serialize)]
pub struct Targets {
    pub all: bool,
    pub unnamed: bool,
    pub named: BTreeSet<String>,
}

impl Targets {
    pub fn is_empty(&self) -> bool {
        !self.all && !self.unnamed && self.named.is_empty()
    }

    pub fn allows(&self, caller: Option<&str>) -> bool {
        self.all || caller.map_or(self.unnamed, |name| self.named.contains(name))
    }
}

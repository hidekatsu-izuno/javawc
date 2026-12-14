//! Resolved module visibility shared by the application and its dynamically compiled classes.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub const SECTION: &str = "javawc.module-access";
pub const READABILITY_SECTION: &str = "javawc.module-readability";
pub const NATIVE_SECTION: &str = "javawc.module-native-access";
pub const MODULE_NAME: usize = 0;
pub const MODULE_LOADER: usize = 1;
pub const MODULE_ID: usize = 2;

pub type Catalogue = BTreeMap<String, BTreeMap<String, Package>>;
pub type Readability = BTreeMap<String, Targets>;

#[derive(Default, Deserialize, Serialize)]
pub struct Package {
    #[serde(default, skip_serializing_if = "Targets::is_empty")]
    pub exports: Targets,
    #[serde(default, skip_serializing_if = "Targets::is_empty")]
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

/// Only the relations needed by the application are materialized. Images
/// defining classes at runtime retain all relations for future queries.
pub const GRAPH_SECTION: &str = "javawc.module-graph.lz4.v1";

#[derive(Default, Deserialize, Serialize)]
pub struct Graph {
    pub packages: Catalogue,
    pub reads: Readability,
    pub uses: BTreeMap<String, ServiceUses>,
}

#[derive(Deserialize, Serialize)]
pub struct ServiceUses {
    pub automatic: bool,
    pub services: BTreeSet<String>,
}

impl Graph {
    pub fn encode(&self) -> anyhow::Result<Vec<u8>> {
        let mut encoder = lz4::EncoderBuilder::new().level(4).build(Vec::new())?;
        {
            use std::io::{BufWriter, Write};
            let mut writer = BufWriter::new(&mut encoder);
            serde_json::to_writer(&mut writer, self)?;
            writer.flush()?;
        }
        let (bytes, status) = encoder.finish();
        status?;
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> anyhow::Result<Self> {
        // Decode incrementally without trusting a declared output size.
        let mut decoder = lz4::Decoder::new(bytes)?;
        let graph = serde_json::from_reader(std::io::BufReader::new(&mut decoder))?;
        decoder.finish().1?;
        Ok(graph)
    }
}

// Operations shared by the generated Module methods and the store's module graph.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
#[repr(i32)]
pub enum Update {
    Read,
    Export,
    Open,
    Use,
}
pub const ILLEGAL_CALLER: i32 = 1;
pub const UNKNOWN_PACKAGE: i32 = 2;

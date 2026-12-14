use crate::wasm::archive_runtime::jar_manifest::{Parser, Record};
use anyhow::{Result, bail};
use std::collections::BTreeMap;

type Attributes = BTreeMap<String, String>;

/// JAR main attributes and attributes for case-sensitive package paths.
#[derive(Clone, Debug, Default)]
pub(crate) struct Manifest {
    main: Attributes,
    packages: BTreeMap<String, Attributes>,
}

impl Manifest {
    pub(crate) fn parse(bytes: &[u8], release: u16) -> Result<Self> {
        let mut parser = Parser::new(release);
        parser.push(bytes, true);
        let mut manifest = Self::default();
        let mut attributes = Some(&mut manifest.main);
        loop {
            match parser.record() {
                Record::Attribute(name, value) => {
                    if let Some(map) = &mut attributes {
                        map.insert(name.to_ascii_lowercase(), value);
                    }
                }
                Record::Section(name) => {
                    attributes = name
                        .ends_with('/')
                        .then(|| manifest.packages.entry(name).or_default());
                }
                Record::End => return Ok(manifest),
                Record::Invalid(message) => bail!("invalid JAR manifest: {message}"),
                Record::NeedInput => unreachable!("complete manifest supplied"),
            }
        }
    }

    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        self.main
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    pub(crate) fn package_attribute(&self, section: &str, attribute: &str) -> Option<&str> {
        let key = attribute.to_ascii_lowercase();
        self.packages
            .get(section)
            .and_then(|attributes| attributes.get(&key))
            .or_else(|| self.main.get(&key))
            .map(String::as_str)
    }
}

pub(crate) fn physical_lines(mut bytes: &[u8]) -> impl Iterator<Item = (&[u8], usize)> {
    std::iter::from_fn(move || {
        if bytes.is_empty() {
            return None;
        }
        let end = bytes
            .iter()
            .position(|&byte| matches!(byte, b'\r' | b'\n'))
            .unwrap_or(bytes.len());
        let (line, rest) = bytes.split_at(end);
        let terminator = if rest.starts_with(b"\r\n") {
            2
        } else {
            usize::from(!rest.is_empty())
        };
        bytes = &rest[terminator..];
        Some((line, terminator))
    })
}

#[cfg(test)]
mod tests {
    use super::Manifest;

    #[test]
    fn preserves_package_section_overrides_and_main_defaults() {
        let manifest = Manifest::parse(
            b"Manifest-Version: 1.0\r\nSpecification-Version: 1.0\r\nSealed: true\r\n\r\n\
              NaMe: alpha/\r\nspecification-version: 2.\r\n 3\r\nSealed: false\r\n\r\n\
              Name: Alpha/\r\nSpecification-Version: \r\n\r\n",
            25,
        )
        .unwrap();
        assert_eq!(manifest.get("Specification-Version"), Some("1.0"));
        assert_eq!(
            manifest.package_attribute("alpha/", "Specification-Version"),
            Some("2.3")
        );
        assert_eq!(
            manifest.package_attribute("Alpha/", "Specification-Version"),
            Some("")
        );
        assert_eq!(
            manifest.package_attribute("alpha/", "SEALED"),
            Some("false")
        );
        assert_eq!(manifest.package_attribute("beta/", "Sealed"), Some("true"));
    }
}

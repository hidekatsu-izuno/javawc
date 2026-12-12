use std::collections::BTreeMap;

type Attributes = BTreeMap<String, Vec<u8>>;

/// JAR main attributes and attributes for case-sensitive package paths.
#[derive(Clone, Debug, Default)]
pub(crate) struct Manifest {
    main: Attributes,
    packages: BTreeMap<Vec<u8>, Attributes>,
}

impl Manifest {
    pub(crate) fn parse(bytes: &[u8]) -> Self {
        let mut manifest = Self::default();
        let mut main = true;
        let mut attributes = Attributes::new();
        let mut current = None;
        for (line, _) in physical_lines(bytes) {
            if line.is_empty() {
                manifest.add_section(main, std::mem::take(&mut attributes));
                main = false;
                current = None;
                continue;
            }
            if let Some(suffix) = line.strip_prefix(b" ") {
                if let Some(value) = current.as_ref().and_then(|key| attributes.get_mut(key)) {
                    Vec::extend(value, suffix);
                }
                continue;
            }
            current = line
                .iter()
                .position(|&byte| byte == b':')
                .and_then(|colon| {
                    let name = std::str::from_utf8(&line[..colon])
                        .ok()?
                        .to_ascii_lowercase();
                    let value = line[colon + 1..].strip_prefix(b" ")?;
                    attributes.insert(name.clone(), value.to_vec());
                    Some(name)
                });
        }
        manifest.add_section(main, attributes);
        manifest
    }

    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        get(&self.main, &name.to_ascii_lowercase())
    }

    pub(crate) fn package_attribute(&self, section: &str, attribute: &str) -> Option<&str> {
        let key = attribute.to_ascii_lowercase();
        self.packages
            .get(section.as_bytes())
            .and_then(|attributes| get(attributes, &key))
            .or_else(|| get(&self.main, &key))
    }

    fn add_section(&mut self, main: bool, mut attributes: Attributes) {
        if main {
            self.main = attributes;
        } else if let Some(name) = attributes.remove("name")
            && name.ends_with(b"/")
        {
            self.packages
                .entry(name)
                .or_default()
                .append(&mut attributes);
        }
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

fn get<'a>(attributes: &'a Attributes, key: &str) -> Option<&'a str> {
    std::str::from_utf8(attributes.get(key)?).ok()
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
        );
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

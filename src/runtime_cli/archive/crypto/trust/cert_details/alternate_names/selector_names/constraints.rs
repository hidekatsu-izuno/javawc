//! Name-constraint criteria for selectors. A malformed extension or a
//! constraint we cannot evaluate is a failed match.
use super::super::super::super::anchor;
use super::*;
use cert_path::next_element;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::SelectorPathNames.name(),
        |mut caller: Caller<'_, T>, current: Handle, extension: Option<GuestArray>| {
            let Some(ext) = extension else { return Ok(1) };
            let encoded = bytes(&mut caller, &ext)?;
            let mut input = encoded.as_slice();
            let Some((4, der)) = next_element(&mut input) else {
                return Ok(0);
            };
            let Names::Valid(entries) = object::<Names, _>(&caller, &current)? else {
                return Ok(0);
            };
            let Some(targets) = entries
                .iter()
                .map(|n| Some((n.kind, criterion(n)?)))
                .collect::<Option<Vec<_>>>()
            else {
                return Ok(0);
            };
            Ok(i32::from(
                input.is_empty() && permits(der, &targets) == Some(true),
            ))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::SelectorConstraints.name(),
        |mut caller: Caller<'_, T>,
         constraints: GuestArray,
         subject: GuestArray,
         ext: Option<GuestArray>| {
            let encoded = bytes(&mut caller, &constraints)?;
            let Ok(subject) = principal::rfc2253_der(&bytes(&mut caller, &subject)?) else {
                return Ok(0);
            };
            let mut targets = vec![];
            if !subject.is_empty() {
                targets.push((4, Value::Text(subject)));
            }
            if let Some(ext) = ext {
                let Ok(entries) = names_from_extension(&bytes(&mut caller, &ext)?, 25) else {
                    return Ok(0);
                };
                targets.extend(entries.into_iter().map(|n| (n.kind, n.value)));
            }
            Ok(i32::from(permits(&encoded, &targets) == Some(true)))
        },
    )?;
    Ok(())
}

fn permits(mut encoded: &[u8], targets: &[(i32, Value)]) -> Option<bool> {
    anchor::validate(encoded).ok()?;
    let (_, mut groups) = next_element(&mut encoded)?;
    if !encoded.is_empty() {
        return None;
    }
    while !groups.is_empty() {
        let (tag, mut subtrees) = next_element(&mut groups)?;
        let mut bases = Vec::new();
        while !subtrees.is_empty() {
            let (_, mut tree) = next_element(&mut subtrees)?;
            let (kind, raw) = next_element(&mut tree)?;
            if !tree.is_empty() && tree != [0x80, 1, 0] {
                return None;
            }
            bases.push((kind, raw));
        }
        for (kind, value) in targets {
            let mut constrained = false;
            let mut found = false;
            for &(code, raw) in &bases {
                if i32::from(code & 31) != *kind {
                    continue;
                }
                constrained = true;
                found |= within(code, raw, value)?;
            }
            if constrained && found != (tag == 0xa0) {
                return Some(false);
            }
        }
    }
    Some(true)
}

fn within(code: u8, raw: &[u8], value: &Value) -> Option<bool> {
    if code == 0x87 {
        let Value::Text(ip) = value else { return None };
        let address = match ip.parse::<std::net::IpAddr>().ok()? {
            std::net::IpAddr::V4(v) => v.octets().to_vec(),
            std::net::IpAddr::V6(v) => v.octets().to_vec(),
        };
        if raw.len() == address.len() {
            return Some(raw == address);
        }
        if raw.len() != 2 * address.len() {
            return Some(false);
        }
        let (base, mask) = raw.split_at(address.len());
        return Some(
            address
                .iter()
                .zip(base)
                .zip(mask)
                .all(|((&a, &b), &m)| a & m == b & m),
        );
    }
    let base = name(code, raw, 25).ok()?;
    let (Value::Text(text), Value::Text(domain)) = (value, &base.value) else {
        return None;
    };
    let text = text.to_ascii_lowercase();
    let domain = domain.to_ascii_lowercase();
    Some(match code {
        0x81 if domain.contains('@') => text == domain,
        0x81 | 0x86 => {
            let host = if code == 0x81 {
                text.rsplit_once('@')?.1.to_owned()
            } else {
                url::Url::parse(&text).ok()?.host_str()?.to_owned()
            };
            if domain.starts_with('.') {
                host.ends_with(&domain)
            } else {
                host == domain
            }
        }
        0x82 => {
            text == domain
                || text
                    .strip_suffix(&domain)
                    .is_some_and(|prefix| prefix.ends_with('.'))
        }
        0xa4 => {
            text == domain
                || text
                    .strip_suffix(&domain)
                    .is_some_and(|prefix| prefix.ends_with(',') && !prefix.ends_with("\\,"))
        }
        0x88 => text == domain,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subtree(group: u8, kind: u8, base: &[u8]) -> Vec<u8> {
        der(0x30, &der(group, &der(0x30, &der(kind, base))))
    }

    #[test]
    fn dns_subtrees_require_a_label_boundary() {
        let allowed = subtree(0xa0, 0x82, b"example.org");
        let denied = subtree(0xa1, 0x82, b"example.org");
        for (name, expected) in [
            ("EXAMPLE.ORG", true),
            ("a.example.org", true),
            ("noexample.org", false),
        ] {
            let names = [(2, Value::Text(name.into()))];
            assert_eq!(permits(&allowed, &names), Some(expected));
            assert_eq!(permits(&denied, &names), Some(!expected));
        }
    }

    #[test]
    fn all_names_of_a_constrained_kind_must_match() {
        let range = subtree(0xa0, 0x87, &[192, 0, 2, 0, 255, 255, 255, 0]);
        let mut names = vec![
            (2, Value::Text("example.org".into())),
            (7, Value::Text("192.0.2.3".into())),
        ];
        assert_eq!(permits(&range, &names), Some(true));
        names.push((7, Value::Text("192.0.3.2".into())));
        assert_eq!(permits(&range, &names), Some(false));
        assert_eq!(permits(&range[..range.len() - 1], &names), None);
    }
}

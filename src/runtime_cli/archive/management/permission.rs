//! Parsing and comparison of JMX permission values. No host access is granted.
use super::object_name::Name;
use super::*;
use crate::runtime_cli::archive::http::{GuestArray, char_array, string};

const SERVER: [&str; 4] = [
    "createMBeanServer",
    "findMBeanServer",
    "newMBeanServer",
    "releaseMBeanServer",
];
const ACTIONS: [&str; 17] = [
    "addNotificationListener",
    "getAttribute",
    "getClassLoader",
    "getClassLoaderFor",
    "getClassLoaderRepository",
    "getDomains",
    "getMBeanInfo",
    "getObjectInstance",
    "instantiate",
    "invoke",
    "isInstanceOf",
    "queryMBeans",
    "queryNames",
    "registerMBean",
    "removeNotificationListener",
    "setAttribute",
    "unregisterMBean",
];

fn trim(s: &str) -> &str {
    s.trim_matches(|ch: char| ch <= ' ')
}

fn server_mask(name: &str) -> Option<i32> {
    let name = trim(name);
    if name == "*" {
        return Some(15);
    }
    let mut mask = 0;
    for part in name.split(',').filter(|s| !s.is_empty()) {
        mask |= 1 << SERVER.iter().position(|&s| s == trim(part))?;
    }
    if mask & 1 != 0 {
        mask |= 4;
    }
    (mask != 0).then_some(mask)
}
fn canonical(mask: i32) -> String {
    if mask == 15 {
        return "*".into();
    }
    SERVER
        .iter()
        .copied()
        .enumerate()
        .filter_map(|(i, s)| (mask & (1 << i) != 0 && !(i == 2 && mask & 1 != 0)).then_some(s))
        .collect::<Vec<_>>()
        .join(",")
}
fn action_mask(actions: &str) -> Option<i32> {
    if actions == "*" {
        return Some((1 << ACTIONS.len()) - 1);
    }
    let mut mask = 0;
    for action in actions.split(',') {
        let action = action.trim_matches([' ', '\t', '\r', '\n', '\x0c']);
        mask |= 1 << ACTIONS.iter().position(|&s| s == action)?;
    }
    Some(mask)
}

struct Target<'a> {
    class: &'a str,
    member: &'a str,
    object: Option<Name>,
}
impl<'a> Target<'a> {
    fn parse(name: &'a str) -> Option<Self> {
        if name.is_empty() {
            return None;
        }
        let (head, object) = match name.split_once('[') {
            None => (name, ""),
            Some((head, tail)) => (head, tail.strip_suffix(']')?),
        };
        let object = if object == "-" {
            None
        } else {
            Some(Name::parse(&object.encode_utf16().collect::<Vec<_>>())?)
        };
        let (class, member) = head.split_once('#').unwrap_or((head, "*"));
        Some(Self {
            class,
            member,
            object,
        })
    }
    fn implies(&self, other: &Self) -> bool {
        let class = other.class == "-"
            || self.class != "-"
                && (matches!(self.class, "" | "*")
                    || if self.class.ends_with(".*") {
                        other.class.starts_with(&self.class[..self.class.len() - 1])
                    } else {
                        self.class == other.class
                    });
        let member =
            other.member == "-" || matches!(self.member, "" | "*") || self.member == other.member;
        class
            && member
            && match (&self.object, &other.object) {
                (_, None) => true,
                (Some(a), Some(b)) => a.canonical == b.canonical || a.matches(b),
                _ => false,
            }
    }
}
pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::JmxPermission.name(),
        |mut caller: Caller<'_, T>, op: i32, left: GuestArray, right: GuestArray, bits: i32| {
            let name = string(&mut caller, &left)?;
            let mask = match op {
                MBEAN_SERVER_PARSE => server_mask(&name).unwrap_or(0),
                MBEAN_SERVER_UNION => bits,
                MBEAN_PARSE => {
                    let actions = string(&mut caller, &right)?;
                    Target::parse(&name)
                        .and_then(|_| action_mask(&actions))
                        .unwrap_or(0)
                }
                MBEAN_MATCH => {
                    let wanted = string(&mut caller, &right)?;
                    i32::from(
                        Target::parse(&name)
                            .zip(Target::parse(&wanted))
                            .is_some_and(|(a, b)| a.implies(&b)),
                    )
                }
                _ => 0,
            };
            let result = if matches!(op, MBEAN_SERVER_PARSE | MBEAN_SERVER_UNION) {
                char_array(&mut caller, &left, canonical(mask).encode_utf16())?
            } else {
                left
            };
            Ok((result, mask))
        },
    )?;
    Ok(())
}

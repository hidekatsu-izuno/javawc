mod model;

use super::{
    ABSTRACT, ANNOTATION, Constant, ENUM, FINAL, INTERFACE, MODULE, PUBLIC, Pool, SYNTHETIC,
};
use anyhow::{Context, Result, bail, ensure};
use std::fmt;

/// Structural decoding failures that Java code can catch during class definition.
#[derive(Debug)]
pub enum ClassFormatFailure {
    Truncated(usize),
    Magic(u32),
    EmptyPool,
    ThisClass(u16),
    InClass(String, String),
    Member(String),
    PoolReason(String),
    EmptySymbol(u16),
    IllegalSymbol(&'static str, String),
    IllegalSignature(&'static str, String, String),
    TagVersion(u8),
    InvalidIndex(u16),
    HandleKind(usize),
    HandleTarget(u16, &'static str),
    ClassModifiers(u16),
    UnknownTag(u8, usize),
    MissingSlot(usize),
    InvalidUtf8,
    Trailing(usize, String),
}

impl ClassFormatFailure {
    pub fn message(&self, requested: Option<&str>) -> String {
        let name = requested.unwrap_or("<Unknown>");
        let reason = match self {
            Self::Member(message) => return message.clone(),
            Self::PoolReason(reason) => reason.clone(),
            Self::EmptySymbol(index) => {
                return format!(
                    "Illegal zero length constant pool entry at {index} in class {name}"
                );
            }
            Self::IllegalSymbol(kind, symbol) => {
                return format!("Illegal {kind} name \"{symbol}\" in class {name}");
            }
            Self::IllegalSignature(kind, symbol, descriptor) => {
                return format!(
                    "{kind} \"{symbol}\" in class {name} has illegal signature \"{descriptor}\""
                );
            }
            Self::ThisClass(index) => format!("Invalid this class index {index} in constant pool"),
            Self::InClass(reason, actual) => return format!("{reason} in class file {actual}"),
            Self::Truncated(_) => return "Truncated class file".into(),
            Self::Trailing(_, actual) => {
                return format!("Extra bytes at the end of class file {actual}");
            }
            Self::Magic(value) => format!("Incompatible magic value {value}"),
            Self::TagVersion(tag) => {
                format!("Class file version does not support constant tag {tag}")
            }
            Self::InvalidIndex(index) => format!("Invalid constant pool index {index}"),
            Self::HandleKind(index) => {
                format!("Bad method handle kind at constant pool index {index}")
            }
            Self::HandleTarget(index, expected) => {
                return format!(
                    "Invalid constant pool index {index} in class file {name} (not {expected})"
                );
            }
            Self::ClassModifiers(flags) => {
                return format!("Illegal class modifiers in class {name}: 0x{flags:X}");
            }
            Self::EmptyPool => "Illegal constant pool size 0".into(),
            Self::UnknownTag(tag, _) => format!("Unknown constant tag {tag}"),
            Self::MissingSlot(index) => format!("Invalid constant pool entry {index}"),
            Self::InvalidUtf8 => "Illegal UTF8 string in constant pool".into(),
        };
        format!("{reason} in class file {name}")
    }
}

impl fmt::Display for ClassFormatFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Member(message) => f.write_str(message),
            Self::PoolReason(_)
            | Self::EmptySymbol(_)
            | Self::IllegalSymbol(..)
            | Self::IllegalSignature(..) => f.write_str(&self.message(None)),
            Self::ThisClass(index) => write!(f, "invalid this_class index #{index}"),
            Self::InClass(reason, actual) => write!(f, "{reason} in class file {actual}"),
            Self::Truncated(offset) => write!(f, "truncated classfile data at offset {offset}"),
            Self::Magic(_) => f.write_str("invalid classfile magic"),
            Self::TagVersion(tag) => {
                write!(f, "unsupported constant tag {tag} for classfile version")
            }
            Self::InvalidIndex(index) => write!(f, "invalid constant pool index #{index}"),
            Self::HandleKind(index) => write!(f, "bad method handle kind at index {index}"),
            Self::HandleTarget(index, expected) => {
                write!(f, "expected {expected} at constant pool index {index}")
            }
            Self::ClassModifiers(flags) => write!(f, "invalid class modifiers {flags:#x}"),
            Self::EmptyPool => f.write_str("invalid constant pool size"),
            Self::UnknownTag(tag, index) => {
                write!(f, "unknown constant-pool tag {tag} at index {index}")
            }
            Self::MissingSlot(_) => f.write_str("missing reserved constant pool slot"),
            Self::InvalidUtf8 => f.write_str("invalid modified UTF-8 in constant pool"),
            Self::Trailing(offset, _) => write!(f, "trailing classfile data at offset {offset}"),
        }
    }
}

impl std::error::Error for ClassFormatFailure {}

impl Pool {
    // A reference may point forward. Check all entries once the pool is complete,
    // even those which the linked methods will never use.
    pub(super) fn validate_definition(
        &self,
        major: u16,
        mut flags: u16,
        java8: bool,
    ) -> Result<(u16, Option<u16>)> {
        use ClassFormatFailure as Failure;
        use Constant::*;
        const SUPER: u16 = 0x0020;
        if major < 53 {
            flags &= !MODULE;
        }
        let lookup = |i: u16| self.entries.get(usize::from(i));
        let text = |i| -> Result<()> {
            ensure!(
                matches!(lookup(i), Some(AsciiText(_) | Utf16Text(_))),
                Failure::InvalidIndex(i)
            );
            Ok(())
        };
        let name_type = |i| -> Result<()> {
            ensure!(
                matches!(lookup(i), Some(NameAndType(..))),
                Failure::InvalidIndex(i)
            );
            Ok(())
        };
        let mut max_bootstrap = None;
        for (index, entry) in self.entries.iter().enumerate() {
            match *entry {
                Reserved | AsciiText(_) | Utf16Text(_) | Number(_) => {}
                Class(i) | String(i) | MethodType(i) => text(i)?,
                Module(i) | Package(i) => {
                    let tag = if matches!(entry, Module(_)) { 19 } else { 20 };
                    ensure!(flags & MODULE != 0, Failure::UnknownTag(tag, index));
                    text(i)?;
                }
                FieldRef(class, nt) | MethodRef(class, nt) | InterfaceMethodRef(class, nt) => {
                    ensure!(
                        matches!(lookup(class), Some(Class(_))),
                        Failure::InvalidIndex(class)
                    );
                    name_type(nt)?;
                }
                NameAndType(name, descriptor) => {
                    text(name)?;
                    text(descriptor)?;
                }
                InvokeDynamic(bsm, nt) | Dynamic(bsm, nt) => {
                    name_type(nt)?;
                    max_bootstrap = max_bootstrap.max(Some(bsm));
                }
                MethodHandle(kind, i) => {
                    let expected = match kind {
                        1..=4 => "a field",
                        5..=8 => "a method",
                        9 => "an interface method",
                        _ => bail!(Failure::HandleKind(index)),
                    };
                    let target = lookup(i).ok_or(Failure::InvalidIndex(i))?;
                    let valid = match target {
                        FieldRef(..) => kind <= 4,
                        MethodRef(..) => (5..=8).contains(&kind),
                        InterfaceMethodRef(..) => kind == 9 || major >= 52 && matches!(kind, 6 | 7),
                        _ => false,
                    };
                    ensure!(i != 0, Failure::InvalidIndex(i));
                    ensure!(valid, Failure::HandleTarget(i, expected));
                }
            }
        }
        self.validate_symbols(java8)?;
        let interface = flags & INTERFACE != 0;
        if interface && major < 50 {
            flags |= ABSTRACT;
        }
        let invalid = if interface {
            flags & (ABSTRACT | FINAL) != ABSTRACT || major >= 49 && flags & (SUPER | ENUM) != 0
        } else {
            flags & (ABSTRACT | FINAL) == ABSTRACT | FINAL || major >= 49 && flags & ANNOTATION != 0
        };
        let known =
            PUBLIC | FINAL | SUPER | INTERFACE | ABSTRACT | SYNTHETIC | ANNOTATION | ENUM | MODULE;
        ensure!(!invalid, Failure::ClassModifiers(flags & known));
        Ok((flags, max_bootstrap))
    }
    // Validate the original symbols before linking or remapping class names.
    // At this point even forward references have been checked for tag and bounds.
    fn validate_symbols(&self, java8: bool) -> Result<()> {
        use ClassFormatFailure as Failure;
        use Constant::*;
        for entry in &self.entries {
            match *entry {
                Class(i) => {
                    let name = self.text_ref(i)?;
                    let valid = if name.starts_with('[') {
                        let mut rest = name.as_ref();
                        field_slots(&mut rest, None)?.is_some() && rest.is_empty()
                    } else if java8 {
                        !name.is_empty() && !name.contains(['.', ';', '['])
                    } else {
                        name.split('/').all(unqualified)
                    };
                    ensure!(
                        valid,
                        Failure::PoolReason(format!("Illegal class name \"{name}\""))
                    );
                }
                MethodType(i) => {
                    let desc = self.text_ref(i)?;
                    ensure!(
                        method_slots(&desc, false, None)?.is_some(),
                        Failure::IllegalSignature("Method", "type".into(), desc.into_owned())
                    );
                }
                NameAndType(n, d) => {
                    let name = self.text_ref(n)?;
                    let desc = self.text_ref(d)?;
                    ensure!(java8 || !name.is_empty(), Failure::EmptySymbol(n));
                    ensure!(!desc.is_empty(), Failure::EmptySymbol(d));
                    if desc.starts_with('(') {
                        let special = matches!(name.as_ref(), "<init>" | "<clinit>");
                        ensure!(
                            special || (unqualified(&name) && !name.contains(['<', '>'])),
                            Failure::IllegalSymbol("method", name.into_owned())
                        );
                        ensure!(
                            method_slots(&desc, special, None)?.is_some(),
                            Failure::IllegalSignature(
                                "Method",
                                name.into_owned(),
                                desc.into_owned()
                            )
                        );
                    } else {
                        ensure!(
                            unqualified(&name),
                            Failure::IllegalSymbol("field", name.into_owned())
                        );
                        let mut rest = desc.as_ref();
                        ensure!(
                            field_slots(&mut rest, None)?.is_some() && rest.is_empty(),
                            Failure::IllegalSignature(
                                "Field",
                                name.into_owned(),
                                desc.into_owned()
                            )
                        );
                    }
                }
                FieldRef(_, nt)
                | MethodRef(_, nt)
                | InterfaceMethodRef(_, nt)
                | InvokeDynamic(_, nt)
                | Dynamic(_, nt) => {
                    let NameAndType(n, d) = self.entries[usize::from(nt)] else {
                        unreachable!()
                    };
                    let desc = self.text_ref(d)?;
                    let method = !matches!(entry, FieldRef(..) | Dynamic(..));
                    ensure!(
                        desc.starts_with('(') == method,
                        Failure::IllegalSignature(
                            match entry {
                                Dynamic(..) => "CONSTANT_Dynamic",
                                FieldRef(..) => "Field",
                                _ => "Method",
                            },
                            self.text(n)?,
                            desc.into_owned()
                        )
                    );
                    if method && self.text_ref(n)? == "<clinit>" {
                        bail!(Failure::PoolReason(format!(
                            "Bad method name at constant pool index {n}"
                        )));
                    }
                }
                MethodHandle(kind @ 5..=9, i) => {
                    let (MethodRef(_, nt) | InterfaceMethodRef(_, nt)) =
                        self.entries[usize::from(i)]
                    else {
                        unreachable!()
                    };
                    let NameAndType(n, _) = self.entries[usize::from(nt)] else {
                        unreachable!()
                    };
                    if kind != 9 && (self.text_ref(n)? == "<init>") != (kind == 8) {
                        let kind = if kind == 8 { "constructor" } else { "method" };
                        bail!(Failure::PoolReason(format!(
                            "Bad {kind} name at constant pool index {n}"
                        )));
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

use super::{
    BRIDGE, NATIVE, PRIVATE, PROTECTED, STATIC, SYNCHRONIZED, TRANSIENT, VARARGS, VOLATILE,
};
const VISIBILITY: u16 = PUBLIC | PRIVATE | PROTECTED;
const STRICT: u16 = 0x0800;

pub(super) struct MemberChecks<'a> {
    pub class: &'a str,
    pub interface: bool,
    pub major: u16,
    pub java8: bool,
}

impl MemberChecks<'_> {
    pub fn constant(&self, pool: &Pool, index: u16, descriptor: &str) -> Result<()> {
        use super::Number::*;
        let invalid = |reason| ClassFormatFailure::InClass(reason, self.class.into());
        let entry = pool.entries.get(usize::from(index));
        let Some(entry) = entry.filter(|v| !matches!(v, Constant::Reserved)) else {
            bail!(invalid(format!(
                "Bad initial value index {index} in ConstantValue attribute"
            )));
        };
        match (descriptor, entry) {
            ("Z" | "B" | "C" | "S" | "I", Constant::Number(Int(_)))
            | ("F", Constant::Number(Float(_)))
            | ("J", Constant::Number(Long(_)))
            | ("D", Constant::Number(Double(_)))
            | ("Ljava/lang/String;", Constant::String(_)) => Ok(()),
            (d, _) if d.starts_with('L') => bail!(invalid("Bad string initial value".into())),
            (d, _) if d.starts_with('[') => {
                bail!(invalid(format!("Unable to set initial value {index}")))
            }
            _ => bail!(invalid("Inconsistent constant value type".into())),
        }
    }

    pub fn field(&self, flags: u16, name: &str, descriptor: &str) -> Result<()> {
        let class = self.class;
        let known = VISIBILITY | STATIC | FINAL | VOLATILE | TRANSIENT | SYNTHETIC | ENUM;
        let flags = flags & known;
        let valid = if self.interface {
            flags & !(SYNTHETIC | ENUM) == (PUBLIC | STATIC | FINAL)
        } else {
            (flags & VISIBILITY).count_ones() <= 1
                && flags & (FINAL | VOLATILE) != (FINAL | VOLATILE)
        };
        ensure!(
            valid,
            ClassFormatFailure::Member(format!(
                "Illegal field modifiers in class {class}: 0x{flags:X}"
            ))
        );
        self.variable(name, descriptor).map(|_| ())
    }

    pub fn variable(&self, name: &str, descriptor: &str) -> Result<usize> {
        let class = self.class;
        ensure!(
            unqualified(name),
            ClassFormatFailure::Member(format!("Illegal field name \"{name}\" in class {class}"))
        );
        let mut rest = descriptor;
        field_slots(&mut rest, Some(class))?
            .filter(|_| rest.is_empty())
            .with_context(|| {
                ClassFormatFailure::Member(format!(
                    "Field \"{name}\" in class {class} has illegal signature \"{descriptor}\""
                ))
            })
    }

    pub fn method(&self, flags: u16, name: &str, descriptor: &str) -> Result<usize> {
        let class = self.class;
        let strict = if (46..=60).contains(&self.major) {
            STRICT
        } else {
            0
        };
        let known = VISIBILITY
            | STATIC
            | FINAL
            | SYNCHRONIZED
            | BRIDGE
            | VARARGS
            | NATIVE
            | ABSTRACT
            | strict
            | SYNTHETIC;
        let flags = flags & known;
        let init = name == "<init>";
        let clinit = name == "<clinit>";
        let visibility = flags & VISIBILITY;
        let modern_clinit = clinit && !self.java8 && self.major >= 51;
        let valid = if clinit {
            ensure!(
                !modern_clinit || flags & STATIC != 0,
                ClassFormatFailure::InClass("Method <clinit> is not static".into(), class.into())
            );
            true
        } else if self.interface {
            ensure!(
                !init || self.java8,
                ClassFormatFailure::Member(format!(
                    "Interface cannot have a method named <init>, class file {class}"
                ))
            );
            flags & (FINAL | SYNCHRONIZED | NATIVE) == 0
                && if self.major < 52 {
                    visibility == PUBLIC && flags & (STATIC | ABSTRACT) == ABSTRACT
                } else {
                    matches!(visibility, PUBLIC | PRIVATE)
                        && (flags & ABSTRACT == 0 || flags & (PRIVATE | STATIC | strict) == 0)
                }
        } else if init {
            visibility.count_ones() <= 1
                && flags & !(VISIBILITY | VARARGS | strict | SYNTHETIC) == 0
        } else {
            visibility.count_ones() <= 1
                && (flags & ABSTRACT == 0
                    || flags & (PRIVATE | STATIC | FINAL | NATIVE | SYNCHRONIZED | strict) == 0)
        };
        ensure!(
            valid,
            ClassFormatFailure::Member(format!(
                "Method {name} in class {class} has illegal modifiers: 0x{flags:X}"
            ))
        );
        ensure!(
            init || clinit || (unqualified(name) && !name.contains(['<', '>'])),
            ClassFormatFailure::Member(format!("Illegal method name \"{name}\" in class {class}"))
        );
        let params = method_slots(descriptor, init || clinit, Some(class))?;
        let Some(params) = params.filter(|&slots| !modern_clinit || slots == 0) else {
            bail!(ClassFormatFailure::Member(format!(
                "Method \"{name}\" in class {class} has illegal signature \"{descriptor}\""
            )));
        };
        let slots = params + usize::from(flags & STATIC == 0);
        ensure!(
            slots <= 255,
            ClassFormatFailure::InClass(
                "Too many arguments in method signature".into(),
                class.into()
            )
        );
        Ok(slots)
    }
}

fn unqualified(name: &str) -> bool {
    !name.is_empty() && !name.contains(['.', ';', '[', '/'])
}

// Scan the encoded types without loading any classes mentioned in a signature.
fn field_slots(input: &mut &str, class: Option<&str>) -> Result<Option<usize>> {
    let ty = input.trim_start_matches('[');
    let rank = input.len() - ty.len();
    if rank > 255 {
        let reason = "Array type descriptor has more than 255 dimensions".into();
        bail!(match class {
            Some(class) => ClassFormatFailure::InClass(reason, class.into()),
            None => ClassFormatFailure::PoolReason(reason),
        });
    }
    let Some(&tag) = ty.as_bytes().first() else {
        return Ok(None);
    };
    *input = match tag {
        b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' => &ty[1..],
        b'L' => {
            let Some((name, rest)) = ty[1..].split_once(';') else {
                return Ok(None);
            };
            if !name.split('/').all(unqualified) {
                return Ok(None);
            }
            rest
        }
        _ => return Ok(None),
    };
    Ok(Some(if rank == 0 && matches!(tag, b'J' | b'D') {
        2
    } else {
        1
    }))
}

fn method_slots(descriptor: &str, initializer: bool, class: Option<&str>) -> Result<Option<usize>> {
    let Some(mut input) = descriptor.strip_prefix('(') else {
        return Ok(None);
    };
    let mut slots = 0;
    while !input.starts_with(')') {
        let Some(width) = field_slots(&mut input, class)? else {
            return Ok(None);
        };
        slots += width;
    }
    input = &input[1..];
    if input != "V"
        && (initializer || field_slots(&mut input, class)?.is_none() || !input.is_empty())
    {
        return Ok(None);
    }
    Ok(Some(slots))
}

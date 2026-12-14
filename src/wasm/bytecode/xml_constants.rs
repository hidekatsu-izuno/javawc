use super::{concat, datatype, documents, exceptions::Builtin, link::Linker};
use std::io::{Read, Seek};
use wasm_encoder::Instruction as W;

pub(super) const DATATYPES: &[&str] = &[
    "YEARS",
    "MONTHS",
    "DAYS",
    "HOURS",
    "MINUTES",
    "SECONDS",
    "DATETIME",
    "TIME",
    "DATE",
    "GYEARMONTH",
    "GMONTHDAY",
    "GYEAR",
    "GMONTH",
    "GDAY",
    "DURATION",
    "DURATION_DAYTIME",
    "DURATION_YEARMONTH",
];
pub(super) const XPATH: &[&str] = &["STRING", "NUMBER", "BOOLEAN", "NODESET", "NODE"];
pub(super) fn field_index(name: &str) -> Option<usize> {
    DATATYPES[..6].iter().position(|&s| s == name)
}
pub(super) fn emit<R: Read + Seek>(
    builtin: Builtin,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    if let Some(i) = field_index(name) {
        c.extend([
            W::I32Const(i as i32),
            W::Call(concat::word(name, l)),
            W::StructNew(l.builtin_instance(Builtin::Datatype(datatype::Class::Field))),
        ]);
        return;
    }
    let ns = if matches!(builtin, Builtin::Xpath(_)) {
        "http://www.w3.org/1999/XSL/Transform"
    } else if name.starts_with("DURATION_") {
        "http://www.w3.org/2003/11/xpath-datatypes"
    } else {
        "http://www.w3.org/2001/XMLSchema"
    };
    let local = match name {
        "DATETIME" => "dateTime",
        "DATE" => "date",
        "TIME" => "time",
        "GYEAR" => "gYear",
        "GMONTH" => "gMonth",
        "GDAY" => "gDay",
        "GYEARMONTH" => "gYearMonth",
        "GMONTHDAY" => "gMonthDay",
        "DURATION" => "duration",
        "DURATION_DAYTIME" => "dayTimeDuration",
        "DURATION_YEARMONTH" => "yearMonthDuration",
        other => other,
    };
    for s in [ns, local, ""] {
        c.push(W::Call(concat::word(s, l)))
    }
    c.push(W::StructNew(l.builtin_instance(Builtin::Document(
        documents::Class::XmlQualifiedName,
    ))));
}

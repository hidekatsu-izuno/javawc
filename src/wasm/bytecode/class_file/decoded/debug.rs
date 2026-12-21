//! Diagnostic YAML for parsed Class-File API models. Keep the physical pool
//! indices and bytecode offsets even when two entries represent the same value.
use super::{Op, decode, frames};
use crate::java::classfile::{ClassFile, ModelAttribute, ModelAttributes, Number};
use crate::wasm::{archive_runtime::class_file as abi, bytecode::opcodes};
use std::{collections::BTreeMap, fmt::Write};
type Frames = frames::Table;
struct Printer<'a> {
    class: &'a ClassFile,
    meta: &'a ModelAttributes,
    out: String,
}

pub(in crate::wasm) fn render<'a>(
    class: &'a ClassFile,
    meta: &'a ModelAttributes,
    kind: i32,
    index: usize,
    frames: impl Fn(usize) -> Option<&'a Frames>,
) -> Option<String> {
    let mut p = Printer {
        class,
        meta,
        out: String::new(),
    };
    match kind {
        abi::CLASS => {
            p.item(0, "class name", q(&class.name));
            p.line(
                1,
                "version",
                format!("{}.{}", class.version.major, class.version.minor),
            );
            p.line(1, "flags", flags(class.access, kind));
            p.line(
                1,
                "superclass",
                q(class.super_class.as_deref().unwrap_or("")),
            );
            p.line(1, "interfaces", list(&class.interfaces));
            p.line(1, "attributes", attributes(&meta.class));
            p.line(1, "constant pool", "");
            for i in 1..class.pool_size() {
                let [tag, a, b] = class.pool_record(i)?;
                if tag != 0 {
                    p.line(2, i, p.pool(i, tag, a, b)?);
                }
            }
            for attr in &meta.class {
                match attr.name.as_str() {
                    "SourceFile" => p.line(1, "source file", q(class.source_file.as_ref()?)),
                    "Signature" => p.line(1, "signature", q(class.signature.as_ref()?)),
                    "NestHost" => p.line(1, "nest host", q(class.nest_host.as_ref()?)),
                    "NestMembers" => p.line(1, "nest members", list(&class.nest_members)),
                    "PermittedSubclasses" => p.line(
                        1,
                        "permitted subclasses",
                        list(class.permitted_subclasses.as_ref()?),
                    ),
                    "BootstrapMethods" => p.bootstraps()?,
                    "InnerClasses" => {
                        p.line(1, "inner classes", "");
                        for entry in &meta.inner_classes {
                            let inner = q(&entry.inner);
                            let outer = nullable(entry.outer.as_deref());
                            let name = nullable(entry.simple.as_deref());
                            let access = flags(entry.access, abi::INNER_CLASS);
                            p.item(1, "", format!("{{inner class: {inner}, outer class: {outer}, inner name: {name}, flags: {access}}}"));
                        }
                    }
                    "EnclosingMethod" => {
                        let e = class.enclosing_method.as_ref()?;
                        let name = nullable(e.method.as_ref().map(|v| v.0.as_str()));
                        let ty = nullable(e.method.as_ref().map(|v| v.1.as_str()));
                        p.line(
                            1,
                            "enclosing method",
                            format!(
                                "{{class: {}, method name: {name}, method type: {ty}}}",
                                q(&e.class)
                            ),
                        );
                    }
                    _ => {}
                }
            }
            p.line(1, "fields", "");
            for i in 0..class.fields.len() {
                p.field(1, i)?;
            }
            p.line(1, "methods", "");
            for i in 0..class.methods.len() {
                p.method(1, i, &frames)?;
            }
        }
        abi::FIELD => p.field(0, index)?,
        abi::METHOD => p.method(0, index, &frames)?,
        abi::CODE => p.code(1, index, frames(index)?, true)?,
        _ => return None,
    }
    p.out.push('\n');
    Some(p.out)
}

fn nullable(value: Option<&str>) -> String {
    value.map(q).unwrap_or_else(|| "null".into())
}
fn q(s: &str) -> String {
    quote(s.encode_utf16())
}
fn quote(units: impl IntoIterator<Item = u16>) -> String {
    let mut s = String::new();
    let mut escaped = false;
    for n in units {
        match n {
            39 => s.push_str("''"),
            92 => s.push_str("\\\\"),
            34 => s.push_str("\\\""),
            8 => s.push_str("\\b"),
            9 => s.push_str("\\t"),
            10 => s.push_str("\\n"),
            12 => s.push_str("\\f"),
            13 => s.push_str("\\r"),
            32..=126 => {
                s.push(n as u8 as char);
                continue;
            }
            _ => write!(s, "\\u{n:04X}").unwrap(),
        }
        escaped = true;
    }
    if escaped
        || s.is_empty()
        || s.eq_ignore_ascii_case("null")
        || s.starts_with(['-', '?', ':', '#', '&', '*', '!', '|', '>', '%', '@', '`'])
        || s.contains([',', '[', ']', '{', '}'])
    {
        format!("'{s}'")
    } else {
        s
    }
}
fn list(values: &[String]) -> String {
    format!(
        "[{}]",
        values.iter().map(|v| q(v)).collect::<Vec<_>>().join(", ")
    )
}
fn attributes(attrs: &[ModelAttribute]) -> String {
    format!(
        "[{}]",
        attrs
            .iter()
            .map(|v| q(&v.name))
            .collect::<Vec<_>>()
            .join(", ")
    )
}
fn flags(mask: u16, kind: i32) -> String {
    let mut names = vec![];
    for (bit, name) in [
        "PUBLIC",
        "PRIVATE",
        "PROTECTED",
        "STATIC",
        "FINAL",
        if kind == abi::CLASS {
            "SUPER"
        } else {
            "SYNCHRONIZED"
        },
        if kind == abi::FIELD {
            "VOLATILE"
        } else {
            "BRIDGE"
        },
        if kind == abi::FIELD {
            "TRANSIENT"
        } else {
            "VARARGS"
        },
        "NATIVE",
        "INTERFACE",
        "ABSTRACT",
        "STRICT",
        "SYNTHETIC",
        "ANNOTATION",
        "ENUM",
        "MODULE",
    ]
    .iter()
    .enumerate()
    {
        if mask & (1 << bit) != 0 {
            names.push(*name);
        }
    }
    format!("[{}]", names.join(", "))
}
fn handle(k: i32) -> Option<&'static str> {
    [
        "",
        "GETTER",
        "STATIC_GETTER",
        "SETTER",
        "STATIC_SETTER",
        "VIRTUAL",
        "STATIC",
        "SPECIAL",
        "CONSTRUCTOR",
        "INTERFACE_VIRTUAL",
    ]
    .get(k as usize)
    .copied()
}
impl Printer<'_> {
    fn line(&mut self, n: usize, key: impl std::fmt::Display, value: impl std::fmt::Display) {
        write!(self.out, "\n{}{key}: {value}", "    ".repeat(n)).unwrap();
    }
    fn item(&mut self, n: usize, key: &str, value: String) {
        write!(self.out, "\n{}  - ", "    ".repeat(n)).unwrap();
        if !key.is_empty() {
            write!(self.out, "{key}: ").unwrap();
        }
        self.out.push_str(&value);
    }
    fn utf(&self, i: i32) -> Option<String> {
        Some(quote(self.class.pool_utf8(i as usize)?))
    }
    fn name(&self, i: i32) -> Option<String> {
        self.utf(self.class.pool_record(i as usize)?[1])
    }
    fn member(&self, i: i32) -> Option<(String, String, String)> {
        let [_, a, b] = self.class.pool_record(i as usize)?;
        let [_, n, t] = self.class.pool_record(b as usize)?;
        Some((self.name(a)?, self.utf(n)?, self.utf(t)?))
    }
    fn value(&self, i: usize) -> Option<String> {
        let [tag, a, b] = self.class.pool_record(i)?;
        let wide = (a as u32 as u64) | ((b as u64) << 32);
        Some(match tag {
            1 => self.utf(i as i32)?,
            3 => a.to_string(),
            4 => crate::wasm::archive_runtime::floating_text(a as i64, false),
            5 => (wide as i64).to_string(),
            6 => crate::wasm::archive_runtime::floating_text(wide as i64, true),
            7 | 8 | 16 => self.utf(a)?,
            _ => return None,
        })
    }
    fn pool(&self, i: usize, tag: i32, a: i32, b: i32) -> Option<String> {
        let tag_name = [
            "",
            "Utf8",
            "",
            "Integer",
            "Float",
            "Long",
            "Double",
            "Class",
            "String",
            "Fieldref",
            "Methodref",
            "InterfaceMethodref",
            "NameAndType",
            "",
            "",
            "MethodHandle",
            "MethodType",
            "Dynamic",
            "InvokeDynamic",
            "Module",
            "Package",
        ]
        .get(tag as usize)?;
        let data = match tag {
            1 => format!("value: {}", self.value(i)?),
            3..=6 => format!("value: {}", q(&self.value(i)?)),
            7 => format!(
                "class name index: {a}, class internal name: {}",
                self.utf(a)?
            ),
            8 => format!("value index: {a}, value: {}", self.utf(a)?),
            9..=11 | 15 => {
                let (owner, name, ty) = self.member(if tag == 15 { b } else { i as i32 })?;
                let refs = if tag == 15 {
                    format!("reference kind: {}, reference index: {b}", handle(a)?)
                } else {
                    format!("owner index: {a}, name and type index: {b}")
                };
                format!("{refs}, owner: {owner}, name: {name}, type: {ty}")
            }
            12 => format!(
                "name index: {a}, type index: {b}, name: {}, type: {}",
                self.utf(a)?,
                self.utf(b)?
            ),
            16 => format!("descriptor index: {a}, descriptor: {}", self.utf(a)?),
            17 | 18 => {
                let (mh, args) = self.class.bootstrap_record(a as usize)?;
                let [_, name, ty] = self.class.pool_record(b as usize)?;
                format!(
                    "bootstrap method handle index: {mh}, bootstrap method arguments indexes: {args:?}, name and type index: {b}, name: {}, type: {}",
                    self.utf(name)?,
                    self.utf(ty)?
                )
            }
            19 | 20 => {
                let key = if tag == 19 { "module" } else { "package" };
                format!("{key} name index: {a}, {key} name: {}", self.utf(a)?)
            }
            _ => return None,
        };
        Some(format!("{{tag: {tag_name}, {data}}}"))
    }
    fn bootstraps(&mut self) -> Option<()> {
        self.line(1, "bootstrap methods", "");
        for i in 0..self.class.bootstrap_count() {
            let (mh, args) = self.class.bootstrap_record(i)?;
            let [_, kind, reference] = self.class.pool_record(mh as usize)?;
            let (owner, name, _) = self.member(reference)?;
            let args = args
                .iter()
                .map(|&a| self.value(a as usize).unwrap_or_else(|| a.to_string()))
                .collect::<Vec<_>>()
                .join(", ");
            self.item(
                1,
                "",
                format!(
                    "{{index: {i}, kind: {}, owner: {owner}, name: {name}, args: [{args}]}}",
                    handle(kind)?
                ),
            );
        }
        Some(())
    }
    fn field(&mut self, n: usize, i: usize) -> Option<()> {
        let f = self.class.fields.get(i)?;
        self.item(n, "field name", q(&f.name));
        self.line(n + 1, "flags", flags(f.access, abi::FIELD));
        self.line(n + 1, "field type", q(&f.descriptor));
        self.line(n + 1, "attributes", attributes(&self.meta.fields[i]));
        for attr in &self.meta.fields[i] {
            match attr.name.as_str() {
                "ConstantValue" => {
                    self.line(n + 1, "constant value", self.value(attr.first? as usize)?)
                }
                "Signature" => self.line(n + 1, "signature", q(f.signature.as_ref()?)),
                _ => {}
            }
        }
        Some(())
    }
    fn method<'a>(
        &mut self,
        n: usize,
        i: usize,
        frames: impl Fn(usize) -> Option<&'a Frames>,
    ) -> Option<()> {
        let m = self.class.methods.get(i)?;
        self.item(n, "method name", q(&m.name));
        self.line(n + 1, "flags", flags(m.access, abi::METHOD));
        self.line(n + 1, "method type", q(&m.descriptor));
        self.line(n + 1, "attributes", attributes(&self.meta.methods[i]));
        for attr in &self.meta.methods[i] {
            match attr.name.as_str() {
                "Exceptions" => self.line(n + 1, "exceptions", list(&m.exceptions)),
                "Signature" => self.line(n + 1, "signature", q(m.signature.as_ref()?)),
                _ => {}
            }
        }
        if m.code.is_some() {
            self.line(n + 1, "code", "");
            self.code(n + 2, i, frames(i)?, false)?;
        }
        Some(())
    }
    fn code(&mut self, n: usize, i: usize, frames: &Frames, root: bool) -> Option<()> {
        let m = self.class.methods.get(i)?;
        let code = m.code.as_ref()?;
        let data = self.meta.code.get(i)?;
        if root {
            self.item(0, "max stack", code.max_stack.to_string());
        } else {
            self.line(n, "max stack", code.max_stack);
        }
        self.line(n, "max locals", code.max_locals);
        self.line(n, "attributes", attributes(&data.attributes));
        let mut stack = BTreeMap::new();
        let mut variables = &data.variables[0..0];
        for (a, r) in data.attributes.iter().zip(&data.debug_ranges) {
            match a.name.as_str() {
                "LocalVariableTable" | "LocalVariableTypeTable" => {
                    let generic = a.name == "LocalVariableTypeTable";
                    let rows = data.variables.get(r.clone())?;
                    if !generic {
                        variables = rows;
                    }
                    self.line(
                        n,
                        if generic {
                            "local variable types"
                        } else {
                            "local variables"
                        },
                        "",
                    );
                    let key = if generic { "signature" } else { "type" };
                    for v in rows {
                        self.item(
                            n,
                            "",
                            format!(
                                "{{start: {}, end: {}, slot: {}, name: {}, {key}: {}}}",
                                v.start,
                                v.end,
                                v.slot,
                                q(&v.name),
                                q(&v.descriptor)
                            ),
                        );
                    }
                }
                "LineNumberTable" => {
                    self.line(n, "line numbers", "");
                    for (pc, line) in data.raw_lines.get(r.clone())? {
                        self.item(n, "", format!("{{start: {pc}, line number: {line}}}"));
                    }
                }
                "StackMapTable" => {
                    self.line(n, "stack map frames", "");
                    for f in &frames.frames {
                        let row = frame(&f.locals, &f.stack);
                        self.line(n + 1, f.pc, &row);
                        stack.insert(f.pc, row);
                    }
                }
                "CharacterRangeTable" => {
                    self.line(n, "character ranges", "");
                    for v in data.character_ranges.get(r.clone())? {
                        self.item(
                            n,
                            "",
                            format!(
                                "{{start: {}, end: {}, range start: {}, range end: {}, flags: {}}}",
                                v.start, v.end, v.source_start, v.source_end, v.flags
                            ),
                        );
                    }
                }
                _ => {}
            }
        }
        stack.entry(0).or_insert(frame(
            &frames::initial_locals(self.class, m, self.meta.this_index).ok()?,
            &[],
        ));
        let mut handlers = BTreeMap::new();
        for (j, h) in code.handlers.iter().enumerate() {
            for (pc, kind, edge) in [
                (h.start, "try block", "start"),
                (h.end, "try block", "end"),
                (h.target, "exception handler", "start"),
            ] {
                handlers.entry(pc).or_insert_with(Vec::new).push((
                    format!("//{kind} {} {edge}", j + 1),
                    handler(h, "catch type"),
                ));
            }
        }
        for (pc, op) in decode::instructions(self.class, &code.bytes).ok()? {
            if let Some(row) = stack.get(&pc) {
                self.line(n, format!("//stack map frame @{pc}"), row);
            }
            if let Some(rows) = handlers.get(&pc) {
                for (k, v) in rows {
                    self.line(n, k, v);
                }
            }
            let bytes = &code.bytes[pc..];
            let raw = if bytes[0] == 196 {
                0xc400 | i32::from(*bytes.get(1)?)
            } else {
                i32::from(bytes[0])
            };
            let opcode = opcode_name(raw)?;
            let mut row = format!("{{opcode: {opcode}");
            let byte = raw & 255;
            let cp = || Some(u16::from_be_bytes([*bytes.get(1)?, *bytes.get(2)?]) as i32);
            match &op {
                Op::Load(_, slot) | Op::Store(_, slot) | Op::Increment(slot, _) => {
                    write!(row, ", slot: {slot}").ok()?;
                    if let Op::Increment(_, k) = op {
                        write!(row, ", const: {k}").ok()?;
                    }
                    if let Some(v) = variables
                        .iter()
                        .find(|v| v.slot == *slot && v.start <= pc && pc <= v.end)
                    {
                        write!(
                            row,
                            ", type: {}, variable name: {}",
                            q(&v.descriptor),
                            q(&v.name)
                        )
                        .ok()?;
                    }
                }
                Op::Ret(slot) => write!(row, ", slot: {slot}").ok()?,
                Op::Branch { target, .. } | Op::Jsr { target, .. } | Op::Jump(target) => {
                    write!(row, ", target: {target}").ok()?
                }
                Op::Switch(_) => {
                    write!(row, ", targets: {:?}", op.targets().collect::<Vec<_>>()).ok()?
                }
                Op::Null => row.push_str(", constant value: null"),
                Op::Constant(value) => {
                    let text = match value {
                        Number::Int(x) => x.to_string(),
                        Number::Long(x) => x.to_string(),
                        Number::Float(x) => {
                            crate::wasm::archive_runtime::floating_text(*x as i64, false)
                        }
                        Number::Double(x) => {
                            crate::wasm::archive_runtime::floating_text(*x as i64, true)
                        }
                    };
                    write!(row, ", constant value: {text}").ok()?;
                }
                Op::String(s) => {
                    write!(row, ", constant value: {}", quote(s.iter().copied())).ok()?
                }
                Op::NewArray(s) => write!(
                    row,
                    ", dimensions: 1, descriptor: {}",
                    match s.as_str() {
                        "[I" => "int",
                        "[J" => "long",
                        "[D" => "double",
                        "[F" => "float",
                        "[Z" => "boolean",
                        "[C" => "char",
                        "[B" => "byte",
                        "[S" => "short",
                        _ => s,
                    }
                )
                .ok()?,
                Op::NewReferenceArray { component, .. } => {
                    write!(row, ", dimensions: 1, descriptor: {}", q(component)).ok()?
                }
                Op::MultiArray {
                    class, dimensions, ..
                } => write!(row, ", dimensions: {dimensions}, descriptor: {}", q(class)).ok()?,
                _ => match byte {
                    178..=185 => {
                        let (owner, name, ty) = self.member(cp()?)?;
                        let key = if byte <= 181 { "field" } else { "method" };
                        write!(
                            row,
                            ", owner: {owner}, {key} name: {name}, {key} type: {ty}"
                        )
                        .ok()?;
                    }
                    187 | 192 | 193 => write!(row, ", type: {}", self.name(cp()?)?).ok()?,
                    186 => {
                        let [_, bsm, nt] = self.class.pool_record(cp()? as usize)?;
                        let [_, name, ty] = self.class.pool_record(nt as usize)?;
                        let (mh, args) = self.class.bootstrap_record(bsm as usize)?;
                        let [_, kind, r] = self.class.pool_record(mh as usize)?;
                        let (owner, method, _) = self.member(r)?;
                        let values = args
                            .iter()
                            .map(|&a| self.value(a as usize).unwrap_or_else(|| a.to_string()))
                            .collect::<Vec<_>>()
                            .join(", ");
                        write!(row,", name: {}, descriptor: {}, bootstrap method: {} {owner}::{method}, arguments: [{values}]",self.utf(name)?,self.utf(ty)?,handle(kind)?).ok()?;
                    }
                    _ => {}
                },
            }
            row.push('}');
            self.line(n, pc, row);
        }
        if !code.handlers.is_empty() {
            self.line(n, "exception handlers", "");
            for (i, h) in code.handlers.iter().enumerate() {
                self.line(n + 1, format!("handler {}", i + 1), handler(h, "type"));
            }
        }
        Some(())
    }
}
fn opcode_name(byte: i32) -> Option<&'static str> {
    let names = opcodes::constants(opcodes::Class::Opcode);
    if (0..196).contains(&byte) && opcodes::opcode(byte as usize) == byte {
        return names.get(byte as usize).copied();
    }
    names
        .iter()
        .enumerate()
        .find(|(i, _)| opcodes::opcode(*i) == byte)
        .map(|(_, s)| *s)
}
fn handler(h: &crate::java::classfile::ExceptionHandler, key: &str) -> String {
    format!(
        "{{start: {}, end: {}, handler: {}, {key}: {}}}",
        h.start,
        h.end,
        h.target,
        h.class.as_deref().map(q).unwrap_or_else(|| "null".into())
    )
}
fn frame(locals: &[frames::Item], stack: &[frames::Item]) -> String {
    fn items(values: &[frames::Item]) -> String {
        use frames::Item::*;
        values
            .iter()
            .map(|v| match v {
                Simple(n) => [
                    "'?'",
                    "int",
                    "float",
                    "double, double2",
                    "long, long2",
                    "null",
                    "THIS",
                ][*n as usize]
                    .to_owned(),
                Object(name, _) => q(name),
                New(pc) => format!("UNINITIALIZED @{pc}"),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
    format!("{{locals: [{}], stack: [{}]}}", items(locals), items(stack))
}

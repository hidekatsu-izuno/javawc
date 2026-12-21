//! Lazy, ordered Code elements. Reuse the compiler decoder for operand widths,
//! switch alignment, branch offsets and constant pool resolution.
pub mod frames;
pub mod debug;
use super::super::decode::{self, Op, SwitchCases};
use crate::java::classfile::{ClassFile, Number};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeSet;
pub const BASE: i32 = 0x10000;
pub const BYTE: i32 = 0;
pub const HANDLERS: i32 = -1;
pub const COUNT: i32 = 1;
pub const KIND: i32 = 2;
pub const OPCODE: i32 = 3;
pub const A: i32 = 4;
pub const B: i32 = 5;
pub const C: i32 = 6;
pub const D: i32 = 7;
pub const CASE: i32 = 8;
macro_rules! kinds{($($k:ident),*)=>{
 #[derive(Clone,Copy,PartialEq)]
 #[repr(i32)]
 pub enum Kind{$($k),*}
 impl Kind{
 pub const ALL:&[Kind]=&[$(Self::$k),*];
 pub fn name(self)->&'static str{match self{$(Self::$k=>stringify!($k)),*}}
 }
}}
kinds!(
    LabelTarget,
    LineNumber,
    LocalVariable,
    LocalVariableType,
    ExceptionCatch,
    NopInstruction,
    IntrinsicConstantInstruction,
    ArgumentConstantInstruction,
    LoadConstantInstruction,
    LoadInstruction,
    StoreInstruction,
    ArrayLoadInstruction,
    ArrayStoreInstruction,
    StackInstruction,
    OperatorInstruction,
    IncrementInstruction,
    ConvertInstruction,
    BranchInstruction,
    JsrInstruction,
    RetInstruction,
    LookupSwitchInstruction,
    TableSwitchInstruction,
    ReturnInstruction,
    FieldInstruction,
    InvokeInstruction,
    InvokeDynamicInstruction,
    NewObjectInstruction,
    NewPrimitiveArrayInstruction,
    NewReferenceArrayInstruction,
    NewMultiArrayInstruction,
    TypeCheckInstruction,
    MonitorInstruction,
    ThrowInstruction,
    CharacterRange,
    TypeAnnotationAttribute
);
use Kind::*;
pub(super) fn opcode_kind(byte:u8)->Result<Kind> {
    Ok(match byte {
        0 => NopInstruction,
        1..=15 => IntrinsicConstantInstruction,
        16 | 17 => ArgumentConstantInstruction,
        18..=20 => LoadConstantInstruction,
        21..=45 => LoadInstruction,
        46..=53 => ArrayLoadInstruction,
        54..=78 => StoreInstruction,
        79..=86 => ArrayStoreInstruction,
        87..=95 => StackInstruction,
        96..=131 | 148..=152 | 190 => OperatorInstruction,
        132 => IncrementInstruction,
        133..=147 => ConvertInstruction,
        153..=167 | 198..=200 => BranchInstruction,
        168 | 201 => JsrInstruction,
        169 => RetInstruction,
        170 => TableSwitchInstruction,
        171 => LookupSwitchInstruction,
        172..=177 => ReturnInstruction,
        178..=181 => FieldInstruction,
        182..=185 => InvokeInstruction,
        186 => InvokeDynamicInstruction,
        187 => NewObjectInstruction,
        188 => NewPrimitiveArrayInstruction,
        189 => NewReferenceArrayInstruction,
        191 => ThrowInstruction,
        192 | 193 => TypeCheckInstruction,
        194 | 195 => MonitorInstruction,
        197 => NewMultiArrayInstruction,
        _ => anyhow::bail!("Bad opcode {byte}"),
    })
}

struct Row {
    kind: Kind,
    opcode: i32,
    args: [i32; 4],
    text: Vec<Vec<u16>>,
    cases: Vec<(i32, usize)>,
}
impl Row {
    fn set_number(&mut self, number: Number) {
        let (tag, bits) = match number {
            Number::Int(v) => (1, v as i64),
            Number::Long(v) => (2, v),
            Number::Float(v) => (3, v as i64),
            Number::Double(v) => (4, v as i64),
        };
        self.args[0] = tag;
        self.args[1] = bits as i32;
        self.args[2] = (bits >> 32) as i32;
    }
    fn new(kind: Kind, opcode: i32) -> Self {
        Self {
            kind,
            opcode,
            args: [0; 4],
            text: Vec::new(),
            cases: vec![],
        }
    }
    fn pseudo(kind: Kind, operand: usize) -> Self {
        let mut r = Self::new(kind, 0);
        r.args[0] = operand as i32;
        r
    }
}
pub struct Table(Vec<Row>);
impl Table {
    /// A field ConstantValue uses exactly the operands of an ldc at the
    /// same pool index, including the unmangled UTF-16 contents.
    pub fn field_constant(class: &ClassFile, field: usize) -> Option<Self> {
        use crate::java::classfile::Literal;
        let index = class.fields.get(field)?.constant?;
        let mut row = Row::new(Kind::LoadConstantInstruction, 0);
        row.args[3] = i32::from(index);
        match class.literal(index).ok()? {
            Literal::Number(n) => row.set_number(n),
            Literal::String(text) => {
                row.args[0] = 5;
                row.text.push(text);
            }
            Literal::Class(_) => return None,
        }
        Some(Self(vec![row]))
    }

    pub fn read(
        class: &ClassFile,
        method: usize,
        meta: &crate::java::classfile::ModelCode,
        frames: &frames::Table,
    ) -> Result<Self> {
        let code = class
            .methods
            .get(method)
            .and_then(|m| m.code.as_ref())
            .context("No Code attribute")?;
        let ops = decode::instructions(class, &code.bytes)?;
        let mut out = Vec::new();
        let mut labels = ops
            .iter()
            .flat_map(|(_, op)| op.targets())
            .collect::<BTreeSet<_>>();
        labels.extend(&frames.labels);
        labels.extend(&meta.type_labels);
        for (i, handler) in code.handlers.iter().enumerate() {
            labels.extend([handler.start, handler.end, handler.target]);
            let mut row = Row::pseudo(ExceptionCatch, handler.target);
            row.args[1] = handler.start as i32;
            row.args[2] = handler.end as i32;
            row.args[3] = i32::from(meta.catch_types[i]);
            if let Some(name) = &handler.class {
                row.text.push(name.encode_utf16().collect());
            }
            out.push(row)
        }
        // Preserve attribute order, including repeated and interleaved tables.
        if !meta.drop_debug {
            for (position, (attr, range)) in meta.attributes.iter().zip(&meta.debug_ranges).enumerate() {
                match attr.name.as_str() {
                    "RuntimeVisibleTypeAnnotations" | "RuntimeInvisibleTypeAnnotations" => {
                        out.push(Row::pseudo(TypeAnnotationAttribute, position));
                    }
                    "CharacterRangeTable" => {
                        for entry in &meta.character_ranges[range.clone()] {
                            let start = usize::from(entry.start);
                            // The raw end PC is inclusive. Labels use exclusive ends.
                            let end = usize::from(entry.end) + 1;
                            ensure!(start < end && end <= code.bytes.len(), "Invalid character range");
                            labels.extend([start, end]);
                            let mut row = Row::new(CharacterRange, 0);
                            row.args = [
                                ((start << 16) | end) as i32,
                                entry.source_start,
                                entry.source_end,
                                i32::from(entry.flags),
                            ];
                            out.push(row);
                        }
                    }
                    "LocalVariableTable" | "LocalVariableTypeTable" => {
                        for var in &meta.variables[range.clone()] {
                            labels.extend([var.start, var.end]);
                            let mut row = Row::pseudo(
                                if var.generic {
                                    LocalVariableType
                                } else {
                                    LocalVariable
                                },
                                var.slot as usize,
                            );
                            row.args[1] = var.start as i32;
                            row.args[2] = var.end as i32;
                            row.args[3] = (i32::from(var.name_index) << 16) | i32::from(var.descriptor_index);
                            row.text = vec![
                                var.name.encode_utf16().collect(),
                                var.descriptor.encode_utf16().collect(),
                            ];
                            out.push(row);
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut lines = code.lines.iter().peekable();
        for (pc, op) in ops {
            if labels.remove(&pc) {
                out.push(Row::pseudo(LabelTarget, pc))
            }
            while let Some(&(_offset, line)) = lines.next_if(|(offset, _)| *offset <= pc) {
                out.push(Row::pseudo(LineNumber, line as usize))
            }
            let raw = code.bytes[pc];
            let wide = raw == 196;
            let byte = if wide { code.bytes[pc + 1] } else { raw };
            let kind = opcode_kind(byte)?;
            let mut row = Row::new(kind, i32::from(byte) | if wide { 0xc400 } else { 0 });
            let a = &mut row.args;
            match op {
                Op::Load(_, slot) | Op::Store(_, slot) | Op::Ret(slot) => a[0] = slot.into(),
                Op::Increment(slot, n) => {
                    a[0] = slot.into();
                    a[1] = n
                }
                Op::Constant(Number::Int(n)) if kind == ArgumentConstantInstruction => a[0] = n,
                Op::Jump(t) | Op::Jsr { target: t, .. } | Op::Branch { target: t, .. } => {
                    a[0] = t as i32
                }
                Op::Switch(s) => {
                    a[0] = s.default as i32;
                    row.cases = match s.cases {
                        SwitchCases::Table { low, targets } => {
                            a[1] = low;
                            a[2] = low.wrapping_add(targets.len() as i32).wrapping_sub(1);
                            targets
                                .into_iter()
                                .enumerate()
                                .filter_map(|(i, t)| {
                                    (t != s.default).then_some((low.wrapping_add(i as i32), t))
                                })
                                .collect()
                        }
                        SwitchCases::Lookup(pairs) => pairs,
                    };
                    a[3] = row.cases.len() as i32;
                }
                Op::Call {
                    method, interface, ..
                } => {
                    row.text = [method.class, method.name, method.descriptor]
                        .iter()
                        .map(|s| s.encode_utf16().collect())
                        .collect();
                    a[0] = interface as i32
                }
                Op::Field { field, .. } => {
                    row.text = [field.class, field.name, field.descriptor]
                        .iter()
                        .map(|s| s.encode_utf16().collect())
                        .collect()
                }
                Op::InvokeDynamic(index) => {
                    let call = class.dynamic_call(index)?;
                    row.text = vec![
                        vec![],
                        call.name.encode_utf16().collect(),
                        call.descriptor.encode_utf16().collect(),
                    ];
                    a[0] = class
                        .bootstrap_index(index)
                        .context("bootstrap index")?
                        .into();
                    a[1] = index.into()
                }
                Op::New { name, .. }
                | Op::Cast { class: name, .. }
                | Op::NewReferenceArray {
                    component: name, ..
                } => row.text.push(name.encode_utf16().collect()),
                Op::MultiArray {
                    class, dimensions, ..
                } => {
                    row.text.push(class.encode_utf16().collect());
                    a[0] = dimensions.into()
                }
                Op::NewArray(_) => a[0] = code.bytes[pc + 1].into(),
                Op::Constant(number) => row.set_number(number),
                Op::String(text) => {
                    a[0] = 5;
                    row.text.push(text)
                }
                Op::ClassLiteral { name, .. } => {
                    a[0] = 6;
                    row.text.push(name.encode_utf16().collect())
                }
                _ => {}
            }
            // Operand D holds the original pool index, even for duplicate entries.
            if matches!(byte, 18..=20 | 178..=187 | 189 | 192 | 193 | 197) {
                row.args[3] = if byte == 18 {
                    i32::from(code.bytes[pc + 1])
                } else {
                    i32::from(u16::from_be_bytes([code.bytes[pc + 1], code.bytes[pc + 2]]))
                }
            }
            out.push(row);
        }
        if labels.remove(&code.bytes.len()) {
            out.push(Row::pseudo(LabelTarget, code.bytes.len()))
        }
        ensure!(labels.is_empty(), "Invalid branch target");
        Ok(Self(out))
    }
    pub fn number(&self, property: i32, index: usize) -> Option<i32> {
        if property == HANDLERS {
            return Some(
                self.0
                    .iter()
                    .take_while(|r| r.kind == ExceptionCatch)
                    .count() as i32,
            );
        }
        if property == COUNT {
            return Some(self.0.len() as i32);
        }
        let r = self.0.get(index)?;
        Some(match property {
            KIND => r.kind as i32,
            OPCODE => r.opcode,
            A..=D => r.args[(property - A) as usize],
            p if p >= CASE => {
                let (k, t) = r.cases.get(((p - CASE) / 2) as usize)?;
                if p % 2 == 0 { *k } else { *t as i32 }
            }
            _ => return None,
        })
    }
    pub fn text(&self, property: i32, index: usize) -> Option<&[u16]> {
        Some(self.0.get(index)?.text.get(property as usize)?)
    }
}

//! Diagnostic strings for PKIX parameters, results and selectors.
//! Values stay in the guest so application objects retain their own toString.
use super::{Builtin, Class, Import, Linker, PAYLOAD, STRING, cast, field};
use crate::wasm::bytecode::{collections, concat::word, documents::virtual_call};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

#[derive(Clone, Copy)]
pub(super) enum Method {
    Describe(Class),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::TrustAnchor | Class::PkixParameters | Class::PkixBuilderParameters | Class::PkixValidatorResult | Class::PkixBuilderResult | Class::PolicyQualifierInfo | Class::X509CertSelector, "toString", STRING) => Self::Describe(class),
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use Class::*;
        use W::*;
        let Self::Describe(kind) = self;
        let sb = Builtin::StringBuilder;
        let (ty, init) = collections::constructor(class, sb, "()V", l)?;
        let string = virtual_call(
            sb,
            "append",
            "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
            l,
        )?;
        let object = virtual_call(
            sb,
            "append",
            "(Ljava/lang/Object;)Ljava/lang/StringBuilder;",
            l,
        )?;
        let boolean = virtual_call(sb, "append", "(Z)Ljava/lang/StringBuilder;", l)?;
        let integer = virtual_call(sb, "append", "(I)Ljava/lang/StringBuilder;", l)?;
        c.extend([StructNewDefault(ty), LocalTee(1), Call(init)]);
        let text = |s: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
            c.extend([LocalGet(1), Call(word(s, l)), Call(string), Drop])
        };
        let present = |slot, c: &mut Vec<W<'static>>| {
            field(class, slot, 0, c);
            c.extend([RefIsNull, I32Eqz, If(BlockType::Empty)]);
        };
        let line = |label: &str, slot, suffix: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
            text(label, l, c);
            c.push(LocalGet(1));
            field(class, slot, 0, c);
            c.extend([Call(object), Drop]);
            text(suffix, l, c);
        };
        let dump = |slot, l: &mut Linker<R>, c: &mut Vec<W<'static>>| -> Result<()> {
            let bytes = l.classes.load("[B")?;
            let chars = l.classes.load("[C")?;
            c.push(LocalGet(1));
            field(class, slot, 0, c);
            c.extend([
                cast(bytes),
                I32Const(0),
                ArrayNewDefault(chars),
                Call(l.import(Import::CertificateHexDump)),
                cast(chars),
                StructNew(l.runtime_string()),
                Call(string),
                Drop,
            ]);
            Ok(())
        };
        match kind {
            TrustAnchor => {
                text("[\n", l, c);
                present(1, c);
                line("  Trusted CA Public Key: ", 1, "\n", l, c);
                line("  Trusted CA Issuer Name: ", 2, "\n", l, c);
                c.push(Else);
                line("  Trusted CA cert: ", 0, "\n", l, c);
                c.push(End);
                present(4, c);
                text("  Name Constraints: ", l, c);
                dump(4, l, c)?;
                c.push(End);
            }
            PkixValidatorResult | PkixBuilderResult => {
                if kind == PkixBuilderResult {
                    text("PKIXCertPathBuilderResult: [\n", l, c);
                    line("  Certification Path: ", 3, "\n", l, c);
                } else {
                    text("PKIXCertPathValidatorResult: [\n", l, c);
                }
                line("  Trust Anchor: ", 0, "\n", l, c);
                line("  Policy Tree: ", 1, "\n", l, c);
                line("  Subject Public Key: ", 2, "\n]", l, c);
            }
            PkixParameters | PkixBuilderParameters => {
                if kind == PkixBuilderParameters {
                    text("[\n", l, c);
                }
                text("[\n", l, c);
                line("  Trust Anchors: ", 0, "\n", l, c);
                field(class, 1, 0, c);
                c.extend([
                    Call(virtual_call(
                        Builtin::Collections(collections::Class::Set),
                        "isEmpty",
                        "()Z",
                        l,
                    )?),
                    If(BlockType::Empty),
                ]);
                text("  Initial Policy OIDs: any\n", l, c);
                c.push(Else);
                line("  Initial Policy OIDs: [", 1, "]\n", l, c);
                c.push(End);
                line("  Validity Date: ", 2, "\n", l, c);
                line("  Signature Provider: ", 3, "\n", l, c);
                for (bit, label) in [
                    "Default Revocation Enabled",
                    "Explicit Policy Required",
                    "Policy Mapping Inhibited",
                    "Any Policy Inhibited",
                    "Policy Qualifiers Rejected",
                ]
                .iter()
                .enumerate()
                {
                    text(&format!("  {label}: "), l, c);
                    c.push(LocalGet(1));
                    field(class, 4, 0, c);
                    c.extend([
                        I32Const(1 << bit),
                        I32And,
                        I32Eqz,
                        I32Eqz,
                        Call(boolean),
                        Drop,
                    ]);
                    text("\n", l, c);
                }
                line("  Target Cert Constraints: ", 6, "\n", l, c);
                line("  Certification Path Checkers: [", 7, "]\n", l, c);
                line("  CertStores: [", 5, "]\n]", l, c);
                if kind == PkixBuilderParameters {
                    text("  Maximum Path Length: ", l, c);
                    c.push(LocalGet(1));
                    field(class, 8, 0, c);
                    c.extend([Call(integer), Drop]);
                    text("\n]\n", l, c);
                }
            }
            PolicyQualifierInfo => {
                line(
                    "PolicyQualifierInfo: [\n  qualifierID: ",
                    1,
                    "\n  qualifier: ",
                    l,
                    c,
                );
                present(2, c);
                dump(2, l, c)?;
                c.push(Else);
                text("null", l, c);
                c.push(End);
                text("\n]", l, c);
            }
            X509CertSelector => {
                let chars = l.classes.load("[C")?;
                for (slot, label) in [
                    (0, "Certificate"),
                    (1, "Serial Number"),
                    (2, "Issuer"),
                    (3, "Subject"),
                    (6, "matchAllSubjectAltNames flag"),
                    (15, "SubjectAlternativeNames"),
                    (8, "Subject Key Identifier"),
                    (9, "Authority Key Identifier"),
                    (4, "Certificate Valid"),
                    (11, "Private Key Valid"),
                    (12, "Subject Public Key AlgID"),
                    (10, "Subject Public Key"),
                    (7, "Key Usage"),
                    (13, "Extended Key Usage"),
                    (14, "Policy"),
                    (16, "Path to names"),
                ] {
                    if slot == 0 {
                        text("X509CertSelector: [\n", l, c);
                    }
                    if slot == 6 {
                        text("  matchAllSubjectAltNames flag: ", l, c);
                        c.push(LocalGet(1));
                        field(class, slot, 0, c);
                        c.extend([Call(boolean), Drop]);
                        text("\n", l, c);
                        continue;
                    }
                    present(slot, c);
                    match slot {
                        15 | 16 => {
                            text(&format!("  {label}:\n"), l, c);
                            c.push(LocalGet(1));
                            field(class, slot, 0, c);
                            c.extend([
                                RefAsNonNull,
                                I32Const(i32::from(slot == 16)),
                                I32Const(0),
                                ArrayNewDefault(chars),
                                Call(l.import(Import::SelectorNamesText)),
                                cast(chars),
                                StructNew(l.runtime_string()),
                                Call(string),
                                Drop,
                            ]);
                        }
                        8 | 9 => {
                            text(&format!("  {label}: "), l, c);
                            dump(slot, l, c)?;
                            text("\n", l, c);
                        }
                        7 => {
                            text("  Key Usage: KeyUsage [\n", l, c);
                            let flags = l.classes.load("[Z")?;
                            c.push(Block(BlockType::Empty));
                            for (i, label) in [
                                "DigitalSignature",
                                "Non_repudiation",
                                "Key_Encipherment",
                                "Data_Encipherment",
                                "Key_Agreement",
                                "Key_CertSign",
                                "Crl_Sign",
                                "Encipher_Only",
                                "Decipher_Only",
                            ]
                            .iter()
                            .enumerate()
                            {
                                field(class, slot, 0, c);
                                c.extend([
                                    cast(flags),
                                    ArrayLen,
                                    I32Const(i as i32),
                                    I32LeU,
                                    BrIf(0),
                                ]);
                                field(class, slot, 0, c);
                                c.extend([
                                    cast(flags),
                                    I32Const(i as i32),
                                    ArrayGetU(flags),
                                    If(BlockType::Empty),
                                ]);
                                text(&format!("  {label}\n"), l, c);
                                c.push(End);
                            }
                            c.push(End);
                            text("]\n\n", l, c);
                        }
                        _ => line(&format!("  {label}: "), slot, "\n", l, c),
                    }
                    c.push(End);
                }
                text("]", l, c);
            }
            _ => unreachable!(),
        }
        c.extend([LocalGet(1), Call(virtual_call(sb, "toString", STRING, l)?)]);
        Ok(vec![PAYLOAD])
    }
}

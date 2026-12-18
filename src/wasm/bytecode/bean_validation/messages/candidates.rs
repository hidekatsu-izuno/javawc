//! Java's ResourceBundle candidate list is ordered from root to child by
//! the archive runtime. The same script can inherit from different regions,
//! e.g. sr_Latn follows sr_RS or sr_ME. Precompute those combinations here.
use super::*;
use crate::wasm::{archive_runtime::Import, bytecode::standard};

fn has_alias(name: &str) -> bool {
    matches!(
        name.split('_').next(),
        Some("he" | "iw" | "id" | "in" | "ji" | "yi")
    )
}

fn split_script(name: &str) -> Option<(&str, &str)> {
    let (lang, tail) = name.split_once('_')?;
    let (script, rest) = tail.split_once('_').unwrap_or((tail, ""));
    (script.len() == 4 && script.bytes().all(|b| b.is_ascii_alphabetic())).then_some((lang, rest))
}

fn merge(target: &mut Bundle, name: &str, bundles: &BTreeMap<String, Bundle>, script: bool) {
    for end in name.match_indices('_').map(|(i, _)| i).chain([name.len()]) {
        let key = &name[..end];
        if (!script || key.contains('_'))
            && let Some(parent) = bundles.get(key)
        {
            target.0.extend(parent.0.clone());
        }
    }
}

pub(super) const LOCALS: [ValType; 5] =
    [PAYLOAD, ValType::I32, ValType::I32, ValType::I32, PAYLOAD];

impl Messages {
    pub(super) fn compile(mut bundles: BTreeMap<String, Bundle>) -> Self {
        let base = bundles.remove("").unwrap_or_default();
        let mut plan = Self {
            base,
            ..Self::default()
        };
        for name in bundles.keys() {
            let mut inherited = plan.base.clone();
            merge(&mut inherited, name, &bundles, false);
            plan.localized.push((name.clone(), inherited));
        }
        plan.named = plan.localized.len();
        for (script_id, name) in bundles.keys().enumerate() {
            let Some((language, suffix)) = split_script(name) else {
                continue;
            };
            for region_id in 0..plan.named {
                let (region, parent) = &plan.localized[region_id];
                let Some((lang, part)) = region.split_once('_') else {
                    continue;
                };
                if lang != language || split_script(region).is_some() {
                    continue;
                }
                if !suffix.is_empty() && suffix.split('_').next() != part.split('_').next() {
                    continue;
                }
                let mut combined = parent.clone();
                merge(&mut combined, name, &bundles, true);
                if combined.0 == plan.localized[script_id].1.0 {
                    continue;
                }
                let id = plan.localized.len() as i32 + 1;
                plan.localized.push((String::new(), combined));
                plan.regions
                    .entry(script_id)
                    .or_default()
                    .push((region_id as i32 + 1, id));
            }
        }
        plan
    }

    pub(super) fn needs_candidates(&self) -> bool {
        self.localized.iter().any(|(name, _)| {
            split_script(name).is_some()
                || has_alias(name)
                || matches!(name.split('_').next(), Some("zh" | "nb" | "nn" | "no"))
        })
    }

    pub(super) fn select<R: Read + Seek>(
        &self,
        locale_slot: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        const CANDIDATES: u32 = 0;
        const INDEX: u32 = 1;
        const REGION: u32 = 2;
        const RESULT: u32 = 3;
        const NAME: u32 = 4;
        let locale = l.classes.load_builtin(J(C::Locale));
        let string = l.runtime_string();
        let chars = l.classes.load("[C")?;
        l.classes.load("[Ljava/lang/Object;")?;
        let array = l.classes.reference_array().unwrap();
        let release = l.classes.target_release();
        c.push(W::Call(concat::word("ValidationMessages", l)));
        c.extend(standard::backing(string, chars));
        c.extend([
            W::LocalGet(locale_slot),
            cast(locale),
            W::Call(concat::word("", l)),
            cast(string),
            W::I32Const(0),
            W::ArrayNewDefault(array),
            W::Call(l.import(if release == 8 {
                Import::BundleCandidates8
            } else {
                Import::BundleCandidates
            })),
            W::LocalSet(CANDIDATES),
            // Root is already incorporated into every linked bundle.
            W::I32Const(3),
            W::LocalSet(INDEX),
            W::Block(EMPTY),
            W::Loop(EMPTY),
            W::LocalGet(INDEX),
            W::LocalGet(CANDIDATES),
            cast(array),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::Block(EMPTY),
        ]);
        // Each triple contains the primary name, old ISO alias and locale.
        // A primary hit skips the alias, even when both resources exist.
        let aliases = release >= 17 && self.localized.iter().any(|(name, _)| has_alias(name));
        for offset in 0..=i32::from(aliases) {
            c.extend([
                W::LocalGet(CANDIDATES),
                cast(array),
                W::LocalGet(INDEX),
                W::I32Const(offset),
                W::I32Add,
                W::ArrayGet(array),
                W::LocalTee(NAME),
                W::RefIsNull,
                W::BrIf(0),
            ]);
            for (n, (name, _)) in self.localized[..self.named].iter().enumerate() {
                if offset != 0 && !has_alias(name) {
                    continue;
                }
                c.extend([
                    W::LocalGet(NAME),
                    W::Call(concat::word(&format!("ValidationMessages_{name}"), l)),
                    W::Call(l.string_equals()),
                    W::If(EMPTY),
                    W::I32Const(n as i32 + 1),
                ]);
                if split_script(name).is_none() {
                    c.push(W::LocalTee(REGION));
                }
                c.push(W::LocalSet(RESULT));
                if let Some(regions) = self.regions.get(&n) {
                    for &(parent, id) in regions {
                        c.extend([
                            W::LocalGet(REGION),
                            W::I32Const(parent),
                            W::I32Eq,
                            W::If(EMPTY),
                            W::I32Const(id),
                            W::LocalSet(RESULT),
                            W::End,
                        ]);
                    }
                }
                c.extend([W::Br(1), W::End]);
            }
        }
        c.extend([
            W::End,
            W::LocalGet(INDEX),
            W::I32Const(3),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(RESULT),
        ]);
        Ok(())
    }
}

//! Constant-time metadata lookup for direct method handles. The adapter
//! index is already dense, including synthetic handles without a member.

use super::*;

const KIND_BITS: u32 = 4;
const KIND_MASK: u32 = (1 << KIND_BITS) - 1;

#[derive(Default)]
pub(super) struct Metadata {
    // Zero in the upper bits means no reflected declaration. Keep the JVM
    // reference kind even when the target has no entry in the registry.
    rows: Vec<u32>,
    factories: BTreeMap<u8, Vec<W<'static>>>,
}

impl Metadata {
    pub(super) fn expand<R: Read + Seek>(
        &mut self,
        linker: &mut Linker<R>,
        registry: &mut Registry,
    ) -> Result<()> {
        if !linker.indices.contains_key(&Task::DirectHandleMember) {
            return Ok(());
        }
        while let Some(adapter) = linker.handle_adapters.get(self.rows.len()) {
            let reference = adapter.reference_kind;
            let mut word = u32::from(reference);
            let owner = adapter.owner;
            if let Some(target) = adapter.target.clone() {
                let kind = match reference {
                    1..=4 => MemberKind::Field,
                    8 => MemberKind::Constructor,
                    _ => MemberKind::Method,
                };
                if let Some(id) = registry.handle_member(owner, kind, &target, linker)? {
                    ensure!(
                        id < u32::MAX >> KIND_BITS,
                        "too many reflected handle members"
                    );
                    word |= (id + 1) << KIND_BITS;
                    // Register factories during reachability, even though the
                    // table is emitted only after the last adapter is known.
                    self.factories.entry(reference).or_insert_with(|| {
                        let class = linker.builtin_instance(kind.builtin());
                        let mut code = Vec::new();
                        reflection::method_object_with_id(
                            kind,
                            class,
                            W::LocalGet(1),
                            linker.linked_member_factory(kind),
                            &mut code,
                        );
                        code
                    });
                }
            }
            self.rows.push(word);
        }
        Ok(())
    }

    pub(super) fn finalize<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        definitions: &mut [Definition],
    ) -> Result<()> {
        let kind = linker.indices.get(&Task::DirectHandleKind).copied();
        let member = linker.indices.get(&Task::DirectHandleMember).copied();
        if kind.is_none() && member.is_none() {
            return Ok(());
        }
        let count =
            i32::try_from(linker.handle_adapters.len()).context("too many handle adapters")?;
        let (array, bytes) = if member.is_some() {
            debug_assert_eq!(self.rows.len(), linker.handle_adapters.len());
            (
                "[I",
                self.rows.into_iter().flat_map(u32::to_le_bytes).collect(),
            )
        } else {
            (
                "[B",
                linker
                    .handle_adapters
                    .iter()
                    .map(|a| a.reference_kind)
                    .collect(),
            )
        };
        let array = linker
            .classes
            .loaded(array)
            .context("missing handle metadata array")?;
        let global = linker.global(Value::Ref(array));
        let segment = linker.passive_data(bytes);
        let lookup = |code: &mut Vec<W<'static>>| {
            code.extend([
                W::GlobalGet(global),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::I32Const(count),
                W::ArrayNewData {
                    array_type_index: array,
                    array_data_index: segment,
                },
                W::GlobalSet(global),
                W::End,
                W::GlobalGet(global),
                W::RefCastNonNull(HeapType::Concrete(array)),
                W::LocalGet(0),
                if member.is_some() {
                    W::ArrayGet(array)
                } else {
                    W::ArrayGetU(array)
                },
            ]);
        };
        let mut emit = |index: u32, mut body: Body| {
            let Definition::Method(_, target) = &mut definitions[index as usize] else {
                unreachable!("handle metadata definition")
            };
            body.compact();
            *target = body;
        };
        if let Some(index) = kind {
            let mut code = Vec::new();
            lookup(&mut code);
            code.extend([W::I32Const(KIND_MASK as i32), W::I32And, W::End]);
            emit(index, Body::new([], code));
        }
        if let Some(index) = member {
            let mut code = vec![
                W::LocalGet(0),
                W::I32Const(count),
                W::I32GeU,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
            ];
            lookup(&mut code);
            code.extend([
                W::LocalTee(0),
                W::I32Const(KIND_BITS as i32),
                W::I32ShrU,
                W::LocalTee(1),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
                W::LocalGet(1),
                W::I32Const(1),
                W::I32Sub,
                W::LocalSet(1),
                W::LocalGet(0),
                W::I32Const(KIND_MASK as i32),
                W::I32And,
                W::LocalSet(0),
            ]);
            for (reference, factory) in self.factories {
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(reference.into()),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                code.extend(factory);
                code.extend([W::Return, W::End]);
            }
            code.extend([W::Unreachable, W::End]);
            emit(index, Body::new([ValType::I32], code));
        }
        Ok(())
    }
}

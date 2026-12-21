//! ClassFile.verify returns diagnostics as Java objects, including parse failures.
use super::*;
use W::*;

pub(super) const BYTES: &str = "([B)Ljava/util/List;";
pub(super) const MODEL: &str = "(Ljava/lang/classfile/ClassModel;)Ljava/util/List;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Input {
    Path,
    Bytes,
    Model,
}

impl Input {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Path => {
                nonnull(1, l, c);
                let files = Builtin::by_name("java/nio/file/Files").unwrap();
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    Call(static_call(
                        class,
                        files,
                        "readAllBytes",
                        "(Ljava/nio/file/Path;)[B",
                        l,
                    )?),
                    Call(virtual_call(File.builtin(), "verify", BYTES, l)?),
                ]);
                return Ok(vec![]);
            }
            Self::Bytes => parse_input(l, c)?,
            Self::Model => {
                nonnull(1, l, c);
                field(l.builtin_instance(ParsedClass.builtin()), STATE, 1, c);
                c.extend([LocalTee(2), RefIsNull]);
            }
        }
        // A failed parse leaves a null model in local 2 and its message in local 3.
        let array = l.classes.load("[Ljava/lang/Object;")?;
        c.extend([
            If(BlockType::Result(ValType::I32)),
            I32Const(1),
            Else,
            LocalGet(2),
            RefAsNonNull,
            I32Const(abi::VERIFICATION),
            I32Const(abi::COUNT),
            I32Const(0),
            Call(l.import(Import::ClassFileNumber)),
            End,
            LocalTee(5),
            ArrayNewDefault(array),
            LocalSet(4),
        ]);
        code::start(6, 5, c);
        c.extend([
            LocalGet(2),
            RefIsNull,
            If(BlockType::Result(ARRAY)),
            LocalGet(3),
            Else,
            LocalGet(2),
            RefAsNonNull,
            I32Const(abi::VERIFICATION),
            I32Const(abi::NAME),
            LocalGet(6),
        ]);
        chars(l, c)?;
        c.extend([
            Call(l.import(Import::ClassFileText)),
            End,
            RefAsNonNull,
            StructNew(l.runtime_string()),
            LocalSet(7),
            LocalGet(4),
            LocalGet(6),
        ]);
        c.extend(exceptions::new_throwable(
            l.exception(Builtin::VerifyError),
            RefNull(NULL_REF),
            LocalGet(7),
            false,
        ));
        c.push(ArraySet(array));
        code::end(6, c);
        collections::snapshot_list(l, c, |_, c| {
            c.push(LocalGet(4));
            Ok(())
        })?;
        Ok(vec![
            STATE_TYPE,
            ARRAY,
            ValType::Ref(RefType {
                nullable: true,
                heap_type: HeapType::Concrete(array),
            }),
            ValType::I32,
            ValType::I32,
            PAYLOAD,
        ])
    }
}

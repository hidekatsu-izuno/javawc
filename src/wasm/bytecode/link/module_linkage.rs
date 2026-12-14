//! Resolve conditional module access at the first use of a constant pool entry.
//! The JVM remembers a failed resolution even if a later grant would allow it.
use super::*;
use crate::wasm::bytecode::{decode::Op, documents::virtual_call, language};

pub(super) struct Operand {
    owner: u32,
    index: u16,
    descriptor: bool,
    targets: Vec<u32>,
}

impl<R: Read + Seek> Linker<R> {
    pub(in crate::wasm::bytecode) fn begin_module_operand(&mut self, owner: u32, op: &Op) {
        let index = match op {
            Op::Field { class_index, .. } | Op::Call { class_index, .. } => *class_index,
            Op::New { index, .. }
            | Op::NewReferenceArray { index, .. }
            | Op::MultiArray { index, .. }
            | Op::Cast { index, .. }
            | Op::ClassLiteral { index, .. } => *index,
            _ => return,
        };
        self.begin_module_reference(owner, index);
    }

    pub(in crate::wasm::bytecode) fn begin_module_descriptor(&mut self, owner: u32, index: u16) {
        self.begin_module_reference(owner, index);
        if let Some(operand) = &mut self.module_operand {
            operand.descriptor = true;
        }
    }

    pub(in crate::wasm::bytecode) fn begin_module_reference(&mut self, owner: u32, index: u16) {
        if !self.owns_module_graph || !self.classes.shared_builtin_state() {
            return;
        }
        self.module_operand = Some(Operand {
            owner,
            index,
            descriptor: false,
            targets: Vec::new(),
        });
    }

    pub(super) fn defer_module_access(
        &mut self,
        owner: u32,
        target: u32,
        error: &anyhow::Error,
    ) -> bool {
        let Some(operand) = self.module_operand.as_mut() else {
            return false;
        };
        // Missing types, inaccessible non-public classes and hierarchy errors
        // cannot be made accessible by changing exports or readability.
        if owner != operand.owner
            || self.classes.access(target) & PUBLIC == 0
            || !error
                .downcast_ref::<LinkageFailure>()
                .is_some_and(|e| e.class == Builtin::IllegalAccessError)
            || self.classes.module_name(target).is_none()
        {
            return false;
        }
        // A MethodType resolves each reference in its descriptor independently
        // of any CONSTANT_Class for the same type.
        if operand.descriptor {
            if !operand.targets.contains(&target) {
                operand.targets.push(target);
            }
            return true;
        }
        let Some(symbol) = self
            .classes
            .file(owner)
            .and_then(|file| file.class_symbol(operand.index).ok())
        else {
            return false;
        };
        let leaf = symbol.trim_start_matches('[');
        let leaf = if symbol.starts_with('[') {
            leaf.strip_prefix('L')
                .and_then(|n| n.strip_suffix(';'))
                .unwrap_or(leaf)
        } else {
            leaf
        };
        if self.classes.name(target) != leaf {
            return false;
        }
        if operand.targets.is_empty() {
            operand.targets.push(target);
        }
        true
    }

    pub(in crate::wasm::bytecode) fn finish_module_operand(&mut self) -> Vec<u32> {
        let Some(operand) = self.module_operand.take() else {
            return Vec::new();
        };
        operand
            .targets
            .into_iter()
            .map(|target| self.request(Task::ModuleLinkage(operand.owner, operand.index, target)))
            .collect()
    }

    pub(super) fn module_linkage(&mut self, owner: u32, target: u32) -> Result<(Signature, Body)> {
        let module = Builtin::Language(language::Class::Module);
        let can_read = virtual_call(module, "canRead", "(Ljava/lang/Module;)Z", self)?;
        let exported = virtual_call(
            module,
            "isExported",
            "(Ljava/lang/String;Ljava/lang/Module;)Z",
            self,
        )?;
        let caller = self.classes.defining_class(owner);
        let from = self
            .classes
            .module_name(caller)
            .map_or_else(|| "unnamed module".to_owned(), |n| format!("module {n}"));
        let to = self
            .classes
            .module_name(target)
            .context("missing target module")?
            .to_owned();
        let pkg = package(self.classes.name(target)).replace('/', ".");
        let prefix = format!(
            "class {} (in {from}) cannot access class {} (in module {to}) because ",
            self.classes.name(caller).replace('/', "."),
            self.classes.name(target).replace('/', ".")
        );
        let read_error = concat::word(&format!("{prefix}{from} does not read module {to}"), self);
        let export_error = concat::word(
            &format!("{prefix}module {to} does not export {pkg} to {from}"),
            self,
        );
        let mirror = self.classes.load_builtin(Builtin::Class);
        let class = self.class_mirror(caller).1;
        let other = self.boot_module(&to);
        let state = self.global(Value::Int);
        // 0 unresolved, 1 successful, 2 unreadable, 3 not exported.
        let mut code = vec![
            W::GlobalGet(state),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::Call(class),
            W::RefCastNonNull(HeapType::Concrete(mirror)),
            W::StructGet {
                struct_type_index: mirror,
                field_index: resource::lookup::MODULE,
            },
            W::LocalTee(0),
            W::Call(other),
            W::Call(can_read),
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::I32Const(3),
            W::Call(other),
            W::Call(concat::word(&pkg, self)),
            W::LocalGet(0),
            W::Call(exported),
            W::Select,
            W::Else,
            W::I32Const(2),
            W::End,
            W::GlobalSet(state),
            W::End,
            W::GlobalGet(state),
            W::I32Const(1),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::GlobalGet(state),
            W::I32Const(2),
            W::I32Eq,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(read_error),
            W::Else,
            W::Call(export_error),
            W::End,
            W::LocalSet(0),
        ];
        exceptions::throw_new_with_message(
            self.exception(Builtin::IllegalAccessError),
            W::LocalGet(0),
            &mut code,
        );
        code.extend([W::End, W::End]);
        Ok((
            Signature {
                params: vec![],
                result: None,
            },
            Body::new([PAYLOAD], code),
        ))
    }
}

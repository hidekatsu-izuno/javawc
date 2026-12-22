//! Resolve conditional module access at the first use of a constant pool entry.
//! The JVM remembers a failed resolution even if a later grant would allow it.
use super::*;
use crate::wasm::bytecode::{decode::Op, documents::virtual_call, language};

pub(super) struct Operand {
    owner: u32,
    index: u16,
    descriptor: bool,
    targets: Vec<u32>,
    hierarchy: Vec<(u32, u32)>,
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
            hierarchy: Vec::new(),
        });
    }

    pub(super) fn record_hierarchy_operand(&mut self, owner: u32, target: u32) {
        if let Some(operand) = &mut self.module_operand
            && operand.owner == owner
        {
            for &edge in self.classes.hierarchy_checks(target) {
                if !operand.hierarchy.contains(&edge) {
                    operand.hierarchy.push(edge);
                }
            }
        }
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
        // Hierarchy checks are recorded separately from direct access.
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
        let checks = operand
            .hierarchy
            .into_iter()
            .map(|(owner, target)| (target, Some(owner)))
            .chain(operand.targets.into_iter().map(|target| (target, None)));
        checks
            .map(|(target, hierarchy)| {
                self.request(Task::ModuleLinkage(
                    operand.owner,
                    operand.index,
                    target,
                    hierarchy,
                ))
            })
            .collect()
    }

    pub(super) fn module_linkage(
        &mut self,
        owner: u32,
        index: u16,
        target: u32,
        hierarchy: Option<u32>,
    ) -> Result<(Signature, Body)> {
        let module = Builtin::Language(language::Class::Module);
        let can_read = virtual_call(module, "canRead", "(Ljava/lang/Module;)Z", self)?;
        let exported = virtual_call(
            module,
            "isExported",
            "(Ljava/lang/String;Ljava/lang/Module;)Z",
            self,
        )?;
        let caller = hierarchy.unwrap_or_else(|| self.classes.defining_class(owner));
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
        let context = match hierarchy {
            None => "",
            Some(_) if self.classes.is_interface(target) => "superinterface check failed: ",
            Some(_) => "superclass access check failed: ",
        };
        let prefix = format!(
            "{context}class {} (in {from}) cannot access class {} (in module {to}) because ",
            self.classes.name(caller).replace('/', "."),
            self.classes.name(target).replace('/', ".")
        );
        let read_error = concat::word(&format!("{prefix}{from} does not read module {to}"), self);
        let export_error = if self.classes.module_name(caller).is_none() {
            // A cached failure may skip the check above. Recover the same
            // loader's unnamed module without forcing the caller's definition.
            let (scope, module) = self.class_scope(Some(caller));
            let mut error = self.module_for_mirror(scope, module);
            error.push(W::LocalSet(0));
            error.extend(language::module::access_name(&[W::LocalGet(0)], self)?);
            let first = format!(
                "{context}class {} (in ",
                self.classes.name(caller).replace('/', ".")
            );
            let last = format!(
                ") cannot access class {} (in module {to}) because module {to} does not export {pkg} to ",
                self.classes.name(target).replace('/', ".")
            );
            error.extend([
                W::LocalSet(0),
                W::Call(concat::word(&first, self)),
                W::LocalGet(0),
                W::Call(concat::word(&last, self)),
                W::LocalGet(0),
                W::Call(self.concatenate_strings(4)),
            ]);
            error
        } else {
            vec![W::Call(concat::word(
                &format!("{prefix}module {to} does not export {pkg} to {from}"),
                self,
            ))]
        };
        let mirror = self.classes.load_builtin(Builtin::Class);
        let other = self.boot_module(&to);
        let state = self.global(Value::Int);
        // A failed definition can be retried via Class.forName. A symbolic
        // reference has its own permanent failure state in the constant pool.
        let mut code = vec![W::GlobalGet(state)];
        if hierarchy.is_some() && index == 0 {
            code.extend([W::I32Const(1), W::I32Ne]);
        } else {
            code.push(W::I32Eqz);
        }
        code.push(W::If(BlockType::Empty));
        if hierarchy.is_some() {
            // Do not request the class mirror while checking its definition.
            if let Some(name) = self.classes.module_name(caller).map(str::to_owned) {
                code.push(W::Call(self.boot_module(&name)));
            } else {
                let (scope, module) = self.class_scope(Some(caller));
                code.extend(self.module_for_mirror(scope, module));
            }
        } else {
            code.extend([
                W::Call(self.class_mirror(caller).1),
                W::RefCastNonNull(HeapType::Concrete(mirror)),
                W::StructGet {
                    struct_type_index: mirror,
                    field_index: resource::lookup::MODULE,
                },
            ]);
        }
        code.extend([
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
        ]);
        code.extend(export_error);
        code.extend([W::End, W::LocalSet(0)]);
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

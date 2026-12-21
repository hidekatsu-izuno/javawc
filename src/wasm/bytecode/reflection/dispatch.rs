use std::{borrow::Cow, collections::HashMap};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, STATIC};

use super::super::{
    Body, arrays::ARRAY_HEAP, classes::Classes, data::PassiveData, exceptions, link::NULL_REF,
};
use super::{
    Access, Call, Kind, Member, PAYLOAD, Registry, defined,
    executable_pages::{self, Page},
    field,
};

const POLICY: i32 = 3;
const ALLOWED: u8 = 0;
const DENIED: u8 = 1;
const RECEIVER: u8 = 2;
const NEST_FAILURE: u8 = 3;
const INSTANCE: u8 = 4;
const CHECK_FINAL: u8 = 8;
// Only Field.set needs CHECK_FINAL. Method.invoke reuses that bit, preserving
// the packed four-bit permission rows for each caller.
const RUNTIME_METHOD: u8 = 8;

pub(in crate::wasm::bytecode) struct Permissions {
    array: u32,
    global: u32,
    segment: u32,
    length: i32,
    receivers: bool,
    nests: Vec<(i32, u32)>,
}

pub(in crate::wasm::bytecode) fn member_flags<R>(
    registry: &Registry,
    classes: &Classes<R>,
) -> Vec<u8> {
    registry
        .members
        .iter()
        .map(|member| {
            let instance = if member.access & STATIC == 0 {
                INSTANCE
            } else {
                0
            };
            let final_write = if member.kind == Kind::Field
                && member.access & FINAL != 0
                && !field::read_only(member, classes)
            {
                CHECK_FINAL
            } else {
                0
            };
            instance
                | final_write
                | if member.runtime_method {
                    RUNTIME_METHOD
                } else {
                    0
                }
        })
        .collect()
}

impl Permissions {
    pub fn prepare(
        registry: &Registry,
        flags: &[u8],
        caller: u32,
        array: u32,
        global: u32,
        data: &mut PassiveData,
    ) -> Result<Self> {
        let row = &registry.access[&caller];
        debug_assert_eq!(row.len(), flags.len());
        let mut bytes = vec![0; row.len().div_ceil(2)];
        let mut receivers = false;
        let mut nests = Vec::new();
        for (id, (&access, &flag)) in row.iter().zip(flags).enumerate() {
            let policy = match access {
                Access::Allowed => ALLOWED,
                Access::Denied => DENIED,
                Access::Receiver(receiver) => {
                    debug_assert_eq!(receiver, caller);
                    receivers = true;
                    RECEIVER
                }
                Access::NestFailure(throw) => {
                    nests.push((id as i32, throw));
                    NEST_FAILURE
                }
            };
            bytes[id / 2] |= (flag | policy) << ((id % 2) * 4);
        }
        let length = i32::try_from(bytes.len()).context("oversized reflection access table")?;
        Ok(Self {
            array,
            global,
            segment: data.append(bytes),
            length,
            receivers,
            nests,
        })
    }

    fn load(&self, id: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::GlobalGet(self.global),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::I32Const(self.length),
            W::ArrayNewData {
                array_type_index: self.array,
                array_data_index: self.segment,
            },
            W::GlobalSet(self.global),
            W::End,
            W::GlobalGet(self.global),
            W::RefCastNonNull(HeapType::Concrete(self.array)),
            W::LocalGet(id),
            W::I32Const(1),
            W::I32ShrU,
            W::ArrayGetU(self.array),
            W::LocalGet(id),
            W::I32Const(1),
            W::I32And,
            W::I32Const(2),
            W::I32Shl,
            W::I32ShrU,
        ]);
    }
}

pub(in crate::wasm::bytecode) fn updater_policy(
    registry: &Registry,
    permissions: &Permissions,
) -> Body {
    let mut code = Vec::new();
    registry
        .layout
        .expect("reflection layout")
        .member_id(&mut code);
    code.push(W::LocalSet(1));
    permissions.load(1, &mut code);
    code.extend([W::I32Const(POLICY), W::I32And, W::LocalTee(1)]);
    code.extend([
        W::I32Const(i32::from(RECEIVER)),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::I32Const(0),
        W::I32Const(-1),
        W::LocalGet(1),
        W::I32Eqz,
        W::Select,
        W::End,
        W::End,
    ]);
    Body::new([ValType::I32], code)
}

const MEMBERS_PER_TABLE: usize = 128;

struct RoutingTable {
    first: u32,
    labels: Vec<u32>,
    adapters: Vec<u32>,
}

impl RoutingTable {
    fn prepare(call: Call, base: usize, members: &[Member]) -> Option<Self> {
        let arms: Vec<_> = members
            .iter()
            .enumerate()
            .filter_map(|(offset, member)| member.adapters.get(&call).map(|&id| (offset, id)))
            .collect();
        let &(first, _) = arms.first()?;
        let last = arms.last().unwrap().0;
        let mut labels = vec![u32::MAX; last - first + 1];
        let mut adapters = Vec::new();
        let mut targets = HashMap::new();
        for (offset, adapter) in arms {
            labels[offset - first] = *targets.entry(adapter).or_insert_with(|| {
                let label = adapters.len() as u32;
                adapters.push(adapter);
                label
            });
        }
        for label in &mut labels {
            if *label == u32::MAX {
                *label = adapters.len() as u32;
            }
        }
        Some(Self {
            first: (base + first) as u32,
            labels,
            adapters,
        })
    }
}

/// Select the ordinary adapter after the caller-specific checks.
pub(in crate::wasm::bytecode) fn route(
    call: Call,
    registry: &Registry,
    mut register: impl FnMut(u32, Body) -> u32,
) -> Body {
    let mut tables: Vec<_> = registry
        .members
        .chunks(MEMBERS_PER_TABLE)
        .enumerate()
        .filter_map(|(page, members)| {
            RoutingTable::prepare(call, page * MEMBERS_PER_TABLE, members)
        })
        .collect();
    let count = call.dispatch_arity();
    let ranges = executable_pages::ranges(
        tables
            .iter()
            .map(|table| 16 + table.labels.len() + table.adapters.len() * (count as usize + 4)),
    );
    if ranges.is_empty() {
        return emit_tables(call, &mut tables);
    }
    let mut code = Vec::new();
    for range in ranges {
        let first = tables[range.start].first;
        let last = &tables[range.end - 1];
        let last_member = last.first + last.labels.len() as u32 - 1;
        let function = register(first, emit_tables(call, &mut tables[range]));
        let page = Page {
            last_member,
            function,
        };
        page.branch(0, &mut code);
        code.extend((0..count).map(W::LocalGet));
        code.extend([W::Call(function), W::Return, W::End]);
    }
    code.extend([W::Unreachable, W::End]);
    Body::new([], code)
}

fn emit_tables(call: Call, tables: &mut [RoutingTable]) -> Body {
    let count = call.dispatch_arity();
    let mut code = Vec::new();
    for table in tables {
        let fallback = table.adapters.len() as u32;
        code.extend([
            W::LocalGet(0),
            W::I32Const(table.first as i32),
            W::I32Sub,
            W::LocalTee(count),
            W::I32Const(table.labels.len() as i32),
            W::I32LtU,
            W::If(BlockType::Empty),
        ]);
        code.extend((0..=fallback).map(|_| W::Block(BlockType::Empty)));
        code.extend([
            W::LocalGet(count),
            W::BrTable(Cow::Owned(std::mem::take(&mut table.labels)), fallback),
        ]);
        for &adapter in &table.adapters {
            code.push(W::End);
            if call == Call::Construct {
                code.push(W::RefNull(NULL_REF));
            }
            code.extend((1..count).map(W::LocalGet));
            code.extend([W::Call(adapter), W::Return]);
        }
        code.extend([W::End, W::Unreachable, W::End]);
    }
    code.extend([W::Unreachable, W::End]);
    Body::new([ValType::I32], code)
}

pub(in crate::wasm::bytecode) fn dispatcher(
    call: Call,
    release: u16,
    caller: u32,
    registry: &Registry,
    permissions: &Permissions,
    route: u32,
    exceptions: [u32; 2],
    null_receiver: Option<u32>,
    defined_invoke: Option<DefinedMemberCall>,
    cross_image: Option<CrossImageInvocation>,
    cross_image_field: Option<CrossImageField>,
    proxy: Option<ProxyInvocation>,
) -> Body {
    let [null, denied] = exceptions;
    let layout = registry.layout.expect("reflection layout");
    let mut code = vec![W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)];
    code.extend(exceptions::throw_new(null));
    code.push(W::End);
    let id = call.dispatch_arity();
    let flags = id + 1;
    let override_access = id + 2;
    layout.member_id(&mut code);
    code.push(W::LocalSet(id));
    if let Some(defined_invoke) = defined_invoke {
        code.extend([
            W::LocalGet(id),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        if let Some((caller, check)) = defined_invoke.access {
            code.extend([
                W::LocalGet(0),
                W::Call(caller),
                if call == Call::Construct {
                    W::RefNull(NULL_REF)
                } else {
                    W::LocalGet(1)
                },
                W::Call(check),
            ]);
        }
        if call == Call::Construct {
            code.extend([W::LocalGet(0), W::RefNull(NULL_REF), W::LocalGet(1)]);
        } else {
            code.extend((0..call.dispatch_arity()).map(W::LocalGet));
        }
        code.extend([W::Call(defined_invoke.function), W::Return, W::End]);
    }
    let mut locals = vec![ValType::I32; 3];
    if proxy.is_some() || cross_image.is_some() || cross_image_field.is_some() {
        let result = id + locals.len() as u32;
        locals.push(PAYLOAD);
        if let Some(proxy) = proxy {
            proxy.emit(call, layout, result, &mut code);
        }
        if let Some(cross_image) = cross_image {
            cross_image.emit(call, layout, result, &mut code);
        }
        if let Some(field) = cross_image_field {
            let access = defined_invoke
                .expect("linked field access adapter")
                .function;
            field.emit(call, layout, result, access, &mut code);
        }
    }
    permissions.load(id, &mut code);
    code.push(W::LocalSet(flags));
    layout.accessible(&mut code);
    code.push(W::LocalSet(override_access));

    let field = call.kind() == Some(Kind::Field);
    // Access checks dereference the receiver before accessor creation.
    // Java 8 Method.invoke instead defers that check to its accessor.
    if field || call == Call::Invoke && release >= 11 {
        masked(flags, INSTANCE.into(), &mut code);
        code.extend([W::I32Eqz, W::I32Eqz]);
        code.extend([
            W::LocalGet(override_access),
            W::I32Eqz,
            W::I32And,
            W::LocalGet(1),
            W::RefIsNull,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        if let Some(fail) = null_receiver.filter(|_| call == Call::Invoke) {
            code.extend([W::LocalGet(1), W::Call(fail), W::Unreachable]);
        } else {
            code.extend(exceptions::throw_new(null));
        }
        code.push(W::End);
    }
    if !permissions.nests.is_empty() {
        code.extend([
            W::LocalGet(override_access),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        for &(member, throw) in &permissions.nests {
            code.extend([
                W::LocalGet(id),
                W::I32Const(member),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::Call(throw),
                W::Unreachable,
                W::End,
            ]);
        }
        code.push(W::End);
    }
    masked(flags, POLICY, &mut code);
    code.extend([W::I32Eqz, W::LocalGet(override_access), W::I32Or]);
    if permissions.receivers {
        masked(flags, POLICY, &mut code);
        code.extend([
            W::I32Const(RECEIVER.into()),
            W::I32Eq,
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(caller)),
            W::I32And,
            W::I32Or,
        ]);
    }
    require_access(denied, &mut code);
    if call.writes() {
        masked(flags, CHECK_FINAL.into(), &mut code);
        code.extend([W::I32Eqz, W::LocalGet(override_access), W::I32Or]);
        require_access(denied, &mut code);
    }
    if call == Call::Invoke {
        if let (Some(runtime), Some(metadata)) = (cross_image, registry.runtime_method_metadata) {
            // Local Method objects hold an index, whereas the runtime adapter
            // takes a descriptor. Materialize it only after access checks, and
            // leave the original object's ID and cached metadata untouched.
            let method = layout.member_types[Kind::Method as usize].0;
            masked(flags, RUNTIME_METHOD.into(), &mut code);
            code.extend([
                W::If(BlockType::Empty),
                W::LocalGet(override_access),
                W::I32Const(crate::wasm::dynamic_class::BUILTIN_METHOD_ID),
                W::RefNull(NULL_REF),
            ]);
            for getter in metadata {
                code.extend([W::LocalGet(0), W::Call(getter)]);
            }
            code.extend([
                W::I32Const(0),
                W::I32Const(0),
                W::StructNew(method),
                W::Call(runtime.caller),
                W::RefCastNonNull(HeapType::Concrete(layout.class)),
                W::LocalGet(1),
                W::LocalGet(2),
                W::RefCastNullable(ARRAY_HEAP),
                W::I32Const(i32::from(release)),
                W::Call(runtime.builtin),
                W::Return,
                W::End,
            ]);
        }
        for (&(_, member), &adapter) in registry
            .caller_adapters
            .range((caller, 0)..=(caller, u32::MAX))
        {
            code.extend([
                W::LocalGet(id),
                W::I32Const(member as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(adapter),
                W::Return,
                W::End,
            ]);
        }
    }
    code.push(W::LocalGet(id));
    code.extend((1..id).map(W::LocalGet));
    code.push(W::Call(route));
    code.push(W::End);
    Body::new(locals, code)
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct DefinedMemberCall {
    pub function: u32,
    pub access: Option<(u32, u32)>,
}

pub(in crate::wasm::bytecode) struct CrossImageField {
    pub origin: u32,
    pub resolve: u32,
    pub builtin: u32,
    pub unsupported: u32,
}

impl CrossImageField {
    fn emit(
        self,
        call: Call,
        layout: super::Layout,
        result: u32,
        access: u32,
        code: &mut Vec<W<'static>>,
    ) {
        let field = layout.member_types[Kind::Field as usize].0;
        code.extend([
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(field)),
            W::Call(self.origin),
            W::RefCastNonNull(HeapType::Concrete(super::super::classes::OBJECT)),
            W::Call(self.resolve),
            W::LocalTee(result),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::RefTestNonNull(HeapType::Concrete(field)),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(self.unsupported));
        code.push(W::End);
        super::super::documents::field(field, super::MEMBER_ID, result, code);
        code.extend([
            W::I32Const(crate::wasm::dynamic_class::BUILTIN_FIELD_ID),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(result),
        ]);
        code.extend((1..call.dispatch_arity()).map(W::LocalGet));
        code.extend([
            W::LocalGet(0),
            W::Call(self.builtin),
            W::Return,
            W::End,
            W::LocalGet(result),
        ]);
        code.extend((1..call.dispatch_arity()).map(W::LocalGet));
        code.extend([W::Call(access), W::Return, W::End]);
    }
}

pub(in crate::wasm::bytecode) fn can_access(
    layout: super::Layout,
    caller: u32,
    checks: [u32; 3],
    null: u32,
) -> Body {
    let mut code = vec![W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)];
    code.extend(exceptions::throw_new(null));
    code.push(W::End);
    for (kind, check) in Kind::ALL.into_iter().zip(checks) {
        let class = layout.member_types[kind as usize].0;
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(caller),
            W::LocalGet(1),
            W::Call(check),
            W::Return,
            W::End,
        ]);
    }
    layout.accessible(&mut code);
    code.push(W::End);
    Body::new([], code)
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct CrossImageInvocation {
    pub caller: u32,
    pub check: u32,
    pub origin: u32,
    pub resolve: u32,
    pub builtin: u32,
    pub release: u16,
    pub invoke: u32,
    pub unsupported: u32,
}

pub(in crate::wasm::bytecode) struct ProxyInvocation {
    pub caller: u32,
    pub check: u32,
    pub function: u32,
}

impl ProxyInvocation {
    fn emit(self, call: Call, layout: super::Layout, result: u32, code: &mut Vec<W<'static>>) {
        let method = layout.member_types[call.kind().expect("proxy executable") as usize].0;
        code.extend(super::Layout::field(method, 0, defined::OWNER));
        code.extend([
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(method)),
            if call == Call::Construct {
                W::RefNull(NULL_REF)
            } else {
                W::LocalGet(1)
            },
            W::LocalGet(call.dispatch_arity() - 1),
            W::RefCastNullable(ARRAY_HEAP),
            W::Call(self.caller),
            W::RefCastNonNull(HeapType::Concrete(layout.class)),
            W::RefFunc(self.check),
            W::Call(self.function),
            W::LocalSet(result),
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::Return,
            W::End,
            W::End,
        ]);
    }
}

impl CrossImageInvocation {
    fn emit(self, call: Call, layout: super::Layout, result: u32, code: &mut Vec<W<'static>>) {
        let method = layout.member_types[call.kind().unwrap() as usize].0;
        let receiver = if call == Call::Construct {
            W::RefNull(NULL_REF)
        } else {
            W::LocalGet(1)
        };
        let arguments = call.dispatch_arity() - 1;
        code.extend([
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(method)),
            W::Call(self.origin),
            W::RefCastNonNull(HeapType::Concrete(super::super::classes::OBJECT)),
            W::Call(self.resolve),
            W::LocalTee(result),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::RefTestNonNull(HeapType::Concrete(method)),
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(self.unsupported));
        code.extend([
            W::End,
            W::LocalGet(result),
            W::Call(self.caller),
            receiver.clone(),
            W::Call(self.check),
        ]);
        super::super::documents::field(method, super::MEMBER_ID, result, code);
        code.extend([
            W::I32Const(crate::wasm::dynamic_class::BUILTIN_METHOD_ID),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::RefCastNonNull(HeapType::Concrete(method)),
            W::Call(self.caller),
            W::RefCastNonNull(HeapType::Concrete(layout.class)),
            receiver.clone(),
            W::LocalGet(arguments),
            W::RefCastNullable(ARRAY_HEAP),
            W::I32Const(i32::from(self.release)),
            W::Call(self.builtin),
            W::Return,
            W::End,
            W::LocalGet(result),
            receiver,
            W::LocalGet(arguments),
            W::Call(self.invoke),
            W::Return,
            W::End,
        ]);
    }
}

fn masked(local: u32, mask: i32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(local), W::I32Const(mask), W::I32And]);
}

fn require_access(denied: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(denied));
    code.push(W::End);
}

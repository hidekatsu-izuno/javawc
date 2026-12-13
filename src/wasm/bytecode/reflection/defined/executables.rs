use super::*;

pub(in crate::wasm::bytecode) fn enumerate<R: Read + Seek>(
    kind: Kind,
    public: bool,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const OWNER: u32 = 0;
    const METADATA: u32 = 1;
    const SIGNATURES: u32 = 2;
    const OUTPUT: u32 = 3;
    const SIGNATURE: u32 = 4;
    const PARAMETERS: u32 = 5;
    const TYPE: u32 = 6;
    const LENGTH: u32 = 7;
    const INDEX: u32 = 8;
    const PARAMETER_INDEX: u32 = 9;
    const MEMBER: u32 = 10;
    const FLAGS: u32 = 11;
    const PARAMETER_KIND: u32 = 12;
    const CAUSE: u32 = 13;
    const METHOD_NAME: u32 = 14;
    const RETURN: u32 = 15;
    let methods = kind == Kind::Method;
    let throws_slot = if methods { 2 } else { 0 };
    let header = throws_slot + 1;

    let class = linker.builtin_instance(Builtin::Class);
    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let executables = linker
        .classes
        .load(&format!("[L{};", kind.builtin().name()))?;
    let refs = linker
        .classes
        .reference_array()
        .expect("executable signatures");
    let integers = linker.classes.load("[I")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let mut code = Vec::new();
    read_proxy_executables(class, kind, public, linker, &mut code);
    code.extend([
        W::LocalTee(OUTPUT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(OUTPUT),
        W::RefCastNonNull(HeapType::Concrete(executables)),
        W::Return,
        W::End,
    ]);
    documents::field(class, CLASS_ID, OWNER, &mut code);
    code.extend([
        W::I32Const(i32::from(public) | dynamic_class::INCLUDE_THROWS),
        W::I32Const(0),
        W::ArrayNewDefault(integers),
        W::I32Const(0),
        W::ArrayNewDefault(refs),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(if methods {
            Import::ReadDefinedMethods
        } else {
            Import::ReadDefinedConstructors
        })),
        W::LocalTee(SIGNATURES),
        W::RefCastNonNull(HeapType::Concrete(refs)),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::ArrayNewDefault(executables),
        W::LocalSet(OUTPUT),
        W::LocalSet(METADATA),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    references::read_element(SIGNATURES, INDEX, refs, &mut code);
    code.extend([
        W::LocalTee(SIGNATURE),
        W::RefCastNonNull(HeapType::Concrete(refs)),
        W::ArrayLen,
        W::I32Const(header),
        W::I32Sub,
        W::ArrayNewDefault(classes),
        W::LocalSet(PARAMETERS),
        W::I32Const(0),
        W::LocalSet(PARAMETER_INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(PARAMETER_INDEX),
        W::LocalGet(PARAMETERS),
        W::RefCastNonNull(HeapType::Concrete(classes)),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(PARAMETERS),
        W::RefCastNonNull(HeapType::Concrete(classes)),
        W::LocalGet(PARAMETER_INDEX),
        W::LocalGet(SIGNATURE),
        W::RefCastNonNull(HeapType::Concrete(refs)),
        W::LocalGet(PARAMETER_INDEX),
        W::I32Const(header),
        W::I32Add,
        W::ArrayGet(refs),
    ]);
    let resolve = TypeResolution {
        owner: OWNER,
        value: TYPE,
        kind: PARAMETER_KIND,
        cause: CAUSE,
        field: false,
        chars,
        string,
    };
    resolve.emit(linker, &mut code)?;
    code.push(W::ArraySet(classes));
    references::advance(PARAMETER_INDEX, &mut code);

    if methods {
        code.extend([
            W::LocalGet(SIGNATURE),
            W::RefCastNonNull(HeapType::Concrete(refs)),
            W::I32Const(0),
            W::ArrayGet(refs),
            W::RefCastNonNull(HeapType::Concrete(chars)),
            W::StructNew(string),
            W::LocalSet(METHOD_NAME),
            W::LocalGet(SIGNATURE),
            W::RefCastNonNull(HeapType::Concrete(refs)),
            W::I32Const(1),
            W::ArrayGet(refs),
        ]);
        resolve.emit(linker, &mut code)?;
        code.push(W::LocalSet(RETURN));
    }

    // Declared exceptions are resolved by the defining loader after
    // parameter and return types, even if getExceptionTypes is never called.
    code.extend([
        W::LocalGet(SIGNATURE),
        W::RefCastNonNull(HeapType::Concrete(refs)),
        W::I32Const(throws_slot),
        W::ArrayGet(refs),
        W::LocalTee(SIGNATURE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(PARAMETER_INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(PARAMETER_INDEX),
        W::LocalGet(SIGNATURE),
        W::RefCastNonNull(HeapType::Concrete(integers)),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
    ]);
    code.extend([
        W::LocalGet(OWNER),
        W::RefCastNonNull(HeapType::Concrete(class)),
    ]);
    references::read_element(SIGNATURE, PARAMETER_INDEX, integers, &mut code);
    linker.resolve_class_constant(&mut code)?;
    code.push(W::Drop);
    references::advance(PARAMETER_INDEX, &mut code);
    code.push(W::End);

    // The host returns member id and modifiers together for each signature.
    for (offset, local) in [(0, MEMBER), (1, FLAGS)] {
        code.extend([
            W::LocalGet(METADATA),
            W::RefCastNonNull(HeapType::Concrete(integers)),
            W::LocalGet(INDEX),
            W::I32Const(2),
            W::I32Mul,
            W::I32Const(offset),
            W::I32Add,
            W::ArrayGet(integers),
            W::LocalSet(local),
        ]);
    }
    code.extend([
        W::LocalGet(OUTPUT),
        W::RefCastNonNull(HeapType::Concrete(executables)),
        W::LocalGet(INDEX),
    ]);
    ResolvedExecutable {
        owner: OWNER,
        parameters: PARAMETERS,
        member: MEMBER,
        flags: FLAGS,
    }
    .emit(
        methods.then_some(ResolvedMethod {
            name: METHOD_NAME,
            result: ResolvedReturn::Mirror(RETURN),
        }),
        linker,
        &mut code,
    )?;
    code.push(W::ArraySet(executables));
    references::advance(INDEX, &mut code);
    code.extend([W::LocalGet(OUTPUT), W::End]);
    let locals = [PAYLOAD; 6]
        .into_iter()
        .chain([ValType::I32; 6])
        .chain(std::iter::repeat_n(PAYLOAD, if methods { 3 } else { 1 }));
    Ok((
        Signature {
            params: vec![Value::Ref(class)],
            result: Some(Value::Ref(executables)),
        },
        Body::new(locals, code),
    ))
}

pub(super) struct TypeResolution {
    pub owner: u32,
    pub value: u32,
    pub kind: u32,
    pub cause: u32,
    pub field: bool,
    pub chars: u32,
    pub string: u32,
}

impl TypeResolution {
    pub(super) fn emit<R: Read + Seek>(
        &self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        code.extend([
            W::LocalTee(self.value),
            W::RefTestNonNull(HeapType::I31),
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(self.value),
            W::RefCastNonNull(HeapType::I31),
            W::I31GetU,
            W::LocalSet(self.kind),
        ]);
        primitive_mirror(self.kind, linker, code);
        code.extend([
            W::Else,
            W::LocalGet(self.value),
            W::RefCastNonNull(HeapType::Concrete(self.chars)),
            W::StructNew(self.string),
            W::LocalSet(self.value),
        ]);
        resolve_type(self.owner, self.value, self.cause, self.field, linker, code)?;
        code.push(W::End);
        Ok(())
    }
}

fn resolve_type<R: Read + Seek>(
    owner: u32,
    name: u32,
    cause: u32,
    field: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class_not_found = linker.exception(Builtin::ClassNotFoundException);
    let no_definition = linker.exception(Builtin::NoClassDefFoundError);
    let replace =
        documents::virtual_call(Builtin::String, "replace", "(CC)Ljava/lang/String;", linker)?;
    code.push(W::Block(BlockType::Result(PAYLOAD)));
    exceptions::open_catch(code);
    code.push(W::LocalGet(name));
    references::resolve(owner, linker, code)?;
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(cause),
        W::RefTestNonNull(HeapType::Concrete(class_not_found)),
        W::If(BlockType::Empty),
        W::LocalGet(name),
        W::I32Const(i32::from(b'.')),
        W::I32Const(i32::from(b'/')),
        W::Call(replace),
        W::LocalSet(name),
    ]);
    if field && linker.classes.target_release() <= 11 {
        let char_at = documents::virtual_call(Builtin::String, "charAt", "(I)C", linker)?;
        code.extend([
            W::LocalGet(name),
            W::I32Const(0),
            W::Call(char_at),
            W::I32Const(i32::from(b'[')),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::Call(super::super::super::concat::word("L", linker)),
            W::LocalGet(name),
            W::Call(super::super::super::concat::word(";", linker)),
            W::Call(linker.concatenate_strings(3)),
            W::LocalSet(name),
            W::End,
        ]);
    }
    code.extend(exceptions::new_throwable(
        no_definition,
        W::LocalGet(cause),
        W::LocalGet(name),
        true,
    ));
    code.extend([
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(cause),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}

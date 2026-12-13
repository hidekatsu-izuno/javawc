//! Read-modify-write operations on the cooperative guest scheduler. Adapt inputs
//! before reading the witness. No user callback or yield may split the update.
use super::*;

const BOOL: Type = Type::Primitive(Primitive::Boolean);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    CompareSet,
    CompareExchange,
    Set,
    Add,
    And,
    Or,
    Xor,
}

impl Operation {
    fn from_name(name: &str) -> Self {
        match name
            .strip_suffix("Acquire")
            .or_else(|| name.strip_suffix("Release"))
            .unwrap_or(name)
        {
            "compareAndSet" | "weakCompareAndSet" | "weakCompareAndSetPlain" => Self::CompareSet,
            "compareAndExchange" => Self::CompareExchange,
            "getAndSet" => Self::Set,
            "getAndAdd" => Self::Add,
            "getAndBitwiseAnd" => Self::And,
            "getAndBitwiseOr" => Self::Or,
            "getAndBitwiseXor" => Self::Xor,
            _ => unreachable!("unregistered VarHandle operation"),
        }
    }

    fn conditional(self) -> bool {
        matches!(self, Self::CompareSet | Self::CompareExchange)
    }

    fn supports(self, p: Primitive, view: bool) -> bool {
        let floating = matches!(p, Primitive::Float | Primitive::Double);
        match self {
            Self::Add => p != Primitive::Boolean && !(view && floating),
            Self::Or | Self::And | Self::Xor => !floating,
            _ => true,
        }
    }
}

struct Update<'a> {
    args: &'a [Type],
    mode: &'a str,
    result: Type,
    operation: Operation,
    target: Target,
    class: u32,
    coordinate: u32,
    expected: u32,
    update: u32,
    old: u32,
    expected_bits: u32,
    update_bits: u32,
    old_bits: u32,
    little: u32,
    cast: u32,
}

pub(in crate::wasm::bytecode::language::var_handle) fn emit<R: Read + Seek>(
    args: &[Type],
    result: Type,
    name: &str,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let operation = Operation::from_name(name);
    let witness = operation != Operation::CompareSet;
    let operands = 1 + usize::from(operation.conditional());
    let coordinates = args.len().checked_sub(operands);
    if !matches!(coordinates, Some(0..=2))
        || coordinates != Some(0) && !matches!(args[0], Type::Reference(_))
        || coordinates == Some(2) && !can_unbox(args[1], Primitive::Int, linker)
        || !witness && !can_return(Primitive::Boolean, result, linker)
    {
        throw(WRONG_TYPE, linker, &mut code);
        code.push(W::End);
        return Ok(Body::new([], code));
    }
    let first = args.len() as u32 + 1;
    let target = match coordinates {
        Some(0) => Target::Static,
        Some(1) => Target::Instance,
        _ => Target::Element { index: first + 7 },
    };
    let array = matches!(target, Target::Element { .. });
    let op = Update {
        mode: name,
        args,
        result,
        operation,
        target,
        class: linker
            .classes
            .load_builtin(if array { ARRAY } else { FIELD_HANDLE }),
        coordinate: first,
        expected: first + 1,
        update: first + 2,
        old: first + 3,
        expected_bits: first + 4,
        update_bits: first + 5,
        old_bits: first + 6,
        little: first + 8,
        cast: virtual_call(
            Builtin::Class,
            "cast",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?,
    };
    if let Target::Element { index } = target {
        op.view(index, linker, &mut code)?;
    }
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(op.class)),
        W::I32Eqz,
    ]);
    reject(WRONG_TYPE, linker, &mut code);
    field(
        op.class,
        if array { ARRAY_COORDINATE } else { COORDINATE },
        0,
        &mut code,
    );
    code.extend([
        W::LocalTee(op.coordinate),
        W::RefIsNull,
        W::I32Const(i32::from(matches!(target, Target::Static))),
        W::I32Ne,
    ]);
    reject(WRONG_TYPE, linker, &mut code);
    if !array {
        reject_final_write(op.class, name, linker, &mut code);
    }
    let variable = if array { ARRAY_VARIABLE } else { VARIABLE };
    field(op.class, EXACT, 0, &mut code);
    code.push(W::If(BlockType::Empty));
    if !matches!(target, Target::Static) {
        code.extend([
            W::LocalGet(op.coordinate),
            W::Call(args[0].mirror(linker)),
            W::RefEq,
            W::I32Eqz,
        ]);
        reject(WRONG_TYPE, linker, &mut code);
    }
    if array && args[1] != Type::Primitive(Primitive::Int) || !witness && result != BOOL {
        throw(WRONG_TYPE, linker, &mut code);
    }
    for ty in args[args.len() - operands..]
        .iter()
        .copied()
        .chain(witness.then_some(result))
    {
        field(op.class, variable, 0, &mut code);
        code.extend([W::Call(ty.mirror(linker)), W::RefEq, W::I32Eqz]);
        reject(WRONG_TYPE, linker, &mut code);
    }
    code.push(W::End);
    if let Target::Element { index } = target {
        unbox_at(args[1], Primitive::Int, 2, linker, &mut code);
        code.push(W::LocalSet(index));
    }
    for primitive in Primitive::VALUES {
        field(op.class, variable, 0, &mut code);
        code.extend([
            W::Call(linker.primitive_mirror(primitive).1),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        if op.inputs(primitive, linker, &mut code) {
            op.primitive(primitive, linker, &mut code)?;
        }
        code.push(W::End);
    }
    op.reference(variable, linker, &mut code)?;
    code.push(W::End);
    Ok(Body::new(
        [
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I64,
            ValType::I64,
            ValType::I64,
            ValType::I32,
            ValType::I32,
        ],
        code,
    ))
}

impl Update<'_> {
    fn inputs<R: Read + Seek>(
        &self,
        p: Primitive,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> bool {
        let n = self.args.len();
        if !self.operation.supports(p, false) {
            unsupported_mode(self.mode, linker, code);
            return false;
        }
        if self.operation.conditional() && !can_unbox(self.args[n - 2], p, linker)
            || !can_unbox(self.args[n - 1], p, linker)
            || self.operation != Operation::CompareSet && !can_return(p, self.result, linker)
        {
            throw(WRONG_TYPE, linker, code);
            return false;
        }
        for (input, bits) in self
            .operation
            .conditional()
            .then_some((n - 1, self.expected_bits))
            .into_iter()
            .chain([(n, self.update_bits)])
        {
            unbox_at(self.args[input - 1], p, input as u32, linker, code);
            bits_kind(p).to_bits(code);
            code.push(W::LocalSet(bits));
        }
        true
    }

    fn update_block(&self) -> BlockType {
        if self.operation != Operation::CompareSet {
            BlockType::Empty
        } else {
            BlockType::Result(ValType::I32)
        }
    }

    fn begin_update(&self, p: Primitive, code: &mut Vec<W<'static>>) {
        code.push(W::LocalSet(self.old_bits));
        if self.operation.conditional() {
            code.extend([
                W::LocalGet(self.old_bits),
                W::LocalGet(self.expected_bits),
                W::I64Eq,
                W::If(self.update_block()),
            ]);
            return;
        }
        if self.operation == Operation::Set {
            return;
        }
        let kind = bits_kind(p);
        for local in [self.old_bits, self.update_bits] {
            code.push(W::LocalGet(local));
            kind.from_bits(code);
        }
        code.push(match (self.operation, p) {
            (Operation::Add, Primitive::Float) => W::F32Add,
            (Operation::Add, Primitive::Double) => W::F64Add,
            (Operation::Add, Primitive::Long) => W::I64Add,
            (Operation::Add, _) => W::I32Add,
            (Operation::And, Primitive::Long) => W::I64And,
            (Operation::And, _) => W::I32And,
            (Operation::Or, Primitive::Long) => W::I64Or,
            (Operation::Or, _) => W::I32Or,
            (Operation::Xor, Primitive::Long) => W::I64Xor,
            (Operation::Xor, _) => W::I32Xor,
            _ => unreachable!(),
        });
        code.extend(crate::wasm::bytecode::link::narrow(p.descriptor()));
        kind.to_bits(code);
        code.push(W::LocalSet(self.update_bits));
    }

    fn finish<R: Read + Seek>(
        &self,
        primitive: Option<Primitive>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        if self.operation != Operation::CompareSet {
            if self.operation.conditional() {
                code.push(W::End);
            }
            if let Some(p) = primitive {
                code.push(W::LocalGet(self.old_bits));
                bits_kind(p).from_bits(code);
                convert_return(p, self.result, linker, code);
            } else {
                code.push(W::LocalGet(self.old));
                reference_result(self.result, self.old, self.cast, linker, code);
            }
        } else {
            code.extend([W::I32Const(1), W::Else, W::I32Const(0), W::End]);
            convert_return(Primitive::Boolean, self.result, linker, code);
        }
        code.push(W::Return);
    }

    fn initialization(&self, primitive: Option<Primitive>, release: u16) -> Option<lazy::Path> {
        if release < 25 || !matches!(self.target, Target::Static) {
            return None;
        }
        let witness = self.operation != Operation::CompareSet;
        Some(lazy::Path::select(
            self.mode,
            primitive,
            self.args
                .iter()
                .copied()
                .chain(witness.then_some(self.result)),
        ))
    }

    fn primitive<R: Read + Seek>(
        &self,
        p: Primitive,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let kind = bits_kind(p);
        if let Target::Element { index } = self.target {
            check_array(self.coordinate, index, self.cast, linker, code);
            let heap = linker.classes.load(&format!("[{}", p.descriptor()))?;
            let slot = [W::LocalGet(1), super::super::cast(heap), W::LocalGet(index)];
            code.extend(slot.iter().cloned());
            code.push(Component::Primitive(p.descriptor().as_bytes()[0]).get(heap));
            kind.to_bits(code);
            self.begin_update(p, code);
            code.extend(slot);
            code.push(W::LocalGet(self.update_bits));
            kind.from_bits(code);
            code.push(W::ArraySet(heap));
        } else {
            let locals = [self.coordinate, self.update, self.cast];
            access_member(
                self.class,
                self.target,
                false,
                self.initialization(Some(p), linker.classes.target_release()),
                locals,
                linker,
                code,
            )?;
            code.push(W::LocalSet(self.old));
            field(wrapper(p, linker), 0, self.old, code);
            kind.to_bits(code);
            self.begin_update(p, code);
            code.push(W::LocalGet(self.update_bits));
            kind.from_bits(code);
            code.extend([W::Call(linker.wrapper_factory(p)), W::LocalSet(self.update)]);
            access_member(self.class, self.target, true, None, locals, linker, code)?;
        }
        self.finish(Some(p), linker, code);
        Ok(())
    }

    fn reference<R: Read + Seek>(
        &self,
        variable: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        if !self.operation.conditional() && self.operation != Operation::Set {
            unsupported_mode(self.mode, linker, code);
            return Ok(());
        }
        if self.operation != Operation::CompareSet {
            check_reference_result(self.class, variable, self.result, linker, code)?;
        }
        let n = self.args.len();
        for (input, local) in self
            .operation
            .conditional()
            .then_some((n - 1, self.expected))
            .into_iter()
            .chain([(n, self.update)])
        {
            adapt_reference(
                self.class,
                variable,
                self.args[input - 1],
                [input as u32, local, self.cast],
                linker,
                code,
            )?;
        }
        if let Target::Element { index } = self.target {
            check_array(self.coordinate, index, self.cast, linker, code);
            // Covariant stores validate the replacement even on a failed comparison.
            code.extend([
                W::LocalGet(1),
                W::LocalGet(self.update),
                W::Call(linker.array_helper(Helper::Store)),
            ]);
            linker.classes.load("[Ljava/lang/Object;")?;
            let heap = linker.classes.reference_array().unwrap();
            let slot = [W::LocalGet(1), super::super::cast(heap), W::LocalGet(index)];
            code.extend(slot.iter().cloned());
            code.push(W::ArrayGet(heap));
            self.match_reference(code);
            code.extend(slot);
            code.extend([W::LocalGet(self.update), W::ArraySet(heap)]);
        } else {
            let locals = [self.coordinate, self.update, self.cast];
            access_member(
                self.class,
                self.target,
                false,
                self.initialization(None, linker.classes.target_release()),
                locals,
                linker,
                code,
            )?;
            self.match_reference(code);
            access_member(self.class, self.target, true, None, locals, linker, code)?;
        }
        self.finish(None, linker, code);
        Ok(())
    }

    fn match_reference(&self, code: &mut Vec<W<'static>>) {
        if self.operation == Operation::Set {
            code.push(W::LocalSet(self.old));
            return;
        }
        code.extend([
            W::LocalTee(self.old),
            W::LocalGet(self.expected),
            W::RefEq,
            W::If(self.update_block()),
        ]);
    }

    fn view<R: Read + Seek>(
        &self,
        index: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        for view in View::both(linker)? {
            code.extend([
                W::LocalGet(0),
                W::RefTestNonNull(HeapType::Concrete(view.class)),
                W::If(BlockType::Empty),
            ]);
            if view.buffer.is_some() || linker.classes.target_release() < 25 {
                let array = view.receiver;
                let text = linker.call(
                    OBJECT,
                    &MethodRef {
                        class: Builtin::String.name().into(),
                        name: "valueOf".into(),
                        descriptor: "(I)Ljava/lang/String;".into(),
                    },
                    false,
                )?;
                for (p, kind) in VIEWS {
                    if kind.width() < 4 || !self.operation.supports(p, true) {
                        continue;
                    }
                    field(view.class, KIND, 0, code);
                    code.extend([W::I32Const(p as i32), W::I32Eq, W::If(BlockType::Empty)]);
                    if self.args[0] != Type::Reference(array)
                        || self.args[1] != Type::Primitive(Primitive::Int)
                        || self.args[2..].iter().any(|ty| *ty != Type::Primitive(p))
                        || self.result
                            != if self.operation != Operation::CompareSet {
                                Type::Primitive(p)
                            } else {
                                BOOL
                            }
                    {
                        field(view.class, EXACT, 0, code);
                        reject(WRONG_TYPE, linker, code);
                    }
                    if self.inputs(p, linker, code) {
                        code.push(W::LocalGet(1));
                        linker.checked_cast(array, self.coordinate, code);
                        code.push(W::LocalSet(self.coordinate));
                        unbox_at(self.args[1], Primitive::Int, 2, linker, code);
                        code.push(W::LocalSet(index));
                        let access = ViewAccess {
                            view,
                            input: self.coordinate,
                            index,
                            little: self.little,
                            width: kind.width(),
                        };
                        access.prepare(true, true, text, linker, code);
                        access.bits(None, linker, code);
                        self.begin_update(p, code);
                        access.bits(Some(self.update_bits), linker, code);
                        self.finish(Some(p), linker, code);
                    }
                    code.push(W::End);
                }
            }
            unsupported_mode(self.mode, linker, code);
            code.push(W::End);
        }
        Ok(())
    }
}

// Keep raw IEEE bits so signed zeroes and NaN payloads compare as in HotSpot.
fn bits_kind(p: Primitive) -> Kind {
    match p {
        Primitive::Float => Kind::Float,
        Primitive::Double => Kind::Double,
        Primitive::Long => Kind::Long,
        _ => Kind::Int,
    }
}

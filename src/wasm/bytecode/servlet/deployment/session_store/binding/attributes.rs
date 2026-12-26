//! Version 1 wire format uses UTF-16 lengths. The set of types is closed:
//! data from a store cannot select a constructor or a deserialization hook.
use super::*;
const TAGS: &[(u8, &str)] = &[
    (b's', STR),
    (b'i', "java/lang/Integer"),
    (b'l', "java/lang/Long"),
    (b'b', "java/lang/Boolean"),
    (b'd', "java/lang/Double"),
    (b'f', "java/lang/Float"),
    (b'h', "java/lang/Short"),
    (b'y', "java/lang/Byte"),
    (b'c', "java/lang/Character"),
];
const SB: &str = "java/lang/StringBuilder";
const ENUM: &str = "java/util/Enumeration";

impl<R: Read + Seek> Binding<'_, R> {
    fn warn(&mut self) -> Result<()> {
        let field = FieldRef {
            class: "java/lang/System".into(),
            name: "err".into(),
            descriptor: "Ljava/io/PrintStream;".into(),
        };
        let slot = self.l.field(self.class, self.method, &field, true, false)?;
        self.c
            .extend([Call(self.l.initialize(slot.owner)), GlobalGet(slot.index)]);
        self.literal("Ignoring an unsupported HTTP session attribute");
        self.call("java/io/PrintStream", "println", "(Ljava/lang/String;)V")
    }

    fn append(&mut self, arg: &str) -> Result<()> {
        self.call(SB, "append", &format!("({arg})Ljava/lang/StringBuilder;"))
    }

    fn append_text(&mut self, out: u32, value: u32) -> Result<()> {
        self.c.extend([LocalGet(out), LocalGet(value)]);
        self.call(STR, "length", "()I")?;
        self.append("I")?;
        self.c.push(I32Const(58));
        self.append("C")?;
        self.c.push(LocalGet(value));
        self.append(TEXT)?;
        self.c.push(Drop);
        Ok(())
    }

    pub(super) fn capture(&mut self, session: u32, row: u32) -> Result<Vec<ValType>> {
        const OUT: u32 = 5;
        const NAMES: u32 = 6;
        const NAME: u32 = 7;
        const VALUE: u32 = 8;
        const KIND: u32 = 9;
        self.create(SB, OUT)?;
        self.c.push(LocalGet(OUT));
        self.literal("1;");
        self.append(TEXT)?;
        self.c.extend([Drop, LocalGet(session)]);
        self.call(SESSION, "getAttributeNames", "()Ljava/util/Enumeration;")?;
        self.c
            .extend([LocalSet(NAMES), Block(E), Loop(E), LocalGet(NAMES)]);
        self.call(ENUM, "hasMoreElements", "()Z")?;
        self.c.extend([I32Eqz, BrIf(1), LocalGet(NAMES)]);
        self.call(ENUM, "nextElement", "()Ljava/lang/Object;")?;
        self.c
            .extend([LocalSet(NAME), LocalGet(session), LocalGet(NAME)]);
        self.call(
            SESSION,
            "getAttribute",
            "(Ljava/lang/String;)Ljava/lang/Object;",
        )?;
        self.c
            .extend([LocalTee(VALUE), RefIsNull, BrIf(0), Block(E)]);
        for &(kind, owner) in TAGS {
            let ty = self.l.classes.load(owner)?;
            self.c.push(LocalGet(VALUE));
            self.l.type_test(ty, &mut self.c);
            self.c
                .extend([If(E), I32Const(kind.into()), LocalSet(KIND), Br(1), End]);
        }
        self.warn()?;
        self.c.extend([Br(1), End]);
        self.append_text(OUT, NAME)?;
        self.c.extend([LocalGet(OUT), LocalGet(KIND)]);
        self.append("C")?;
        self.c.extend([Drop, LocalGet(VALUE)]);
        self.call("java/lang/Object", "toString", "()Ljava/lang/String;")?;
        self.c.push(LocalSet(VALUE));
        self.append_text(OUT, VALUE)?;
        self.c.extend([Br(0), End, End]);
        self.start_set(row, SNAPSHOT, "attributes", TEXT)?;
        self.c.push(LocalGet(OUT));
        self.call(SB, "toString", "()Ljava/lang/String;")?;
        self.finish_set(SNAPSHOT, "attributes", TEXT)?;
        let mut locals = vec![PAYLOAD; 7];
        locals.push(ValType::I32);
        Ok(locals)
    }

    // Check every boundary before handing a session to the container.
    // Any failure exits the enclosing load block, which deletes the bad row.
    pub(super) fn validate(&mut self, data: u32) -> Result<()> {
        const LEN: u32 = 9;
        const POS: u32 = 10;
        const START: u32 = 11;
        const SIZE: u32 = 12;
        const DIGIT: u32 = 13;
        self.c.push(LocalGet(data));
        self.call(STR, "length", "()I")?;
        self.c.extend([
            LocalSet(LEN),
            I32Const(2),
            LocalSet(POS),
            Block(E),
            Loop(E),
            LocalGet(POS),
            LocalGet(LEN),
            I32Eq,
            BrIf(1),
        ]);
        for value in [false, true] {
            if value {
                self.c.extend([
                    LocalGet(POS),
                    LocalGet(LEN),
                    I32GeU,
                    BrIf(2),
                    LocalGet(POS),
                    I32Const(1),
                    I32Add,
                    LocalSet(POS),
                ]);
            }
            self.c.extend([
                LocalGet(POS),
                LocalSet(START),
                I32Const(0),
                LocalSet(SIZE),
                Block(E),
                Loop(E),
                LocalGet(POS),
                LocalGet(LEN),
                I32GeU,
                BrIf(4),
                LocalGet(data),
                LocalGet(POS),
            ]);
            self.call(STR, "charAt", "(I)C")?;
            self.c.extend([
                LocalTee(DIGIT),
                I32Const(58),
                I32Eq,
                BrIf(1),
                LocalGet(DIGIT),
                I32Const(48),
                I32Sub,
                LocalTee(DIGIT),
                I32Const(9),
                I32GtU,
                BrIf(4),
                LocalGet(SIZE),
                I32Const(i32::MAX),
                LocalGet(DIGIT),
                I32Sub,
                I32Const(10),
                I32DivU,
                I32GtU,
                BrIf(4),
                LocalGet(SIZE),
                I32Const(10),
                I32Mul,
                LocalGet(DIGIT),
                I32Add,
                LocalSet(SIZE),
                LocalGet(POS),
                I32Const(1),
                I32Add,
                LocalSet(POS),
                Br(0),
                End,
                End,
                LocalGet(POS),
                LocalGet(START),
                I32Eq,
                BrIf(2),
                LocalGet(POS),
                I32Const(1),
                I32Add,
                LocalGet(SIZE),
                I32Add,
                LocalTee(POS),
                LocalGet(LEN),
                I32GtU,
                BrIf(2),
            ]);
        }
        self.c.extend([Br(0), End, End]);
        Ok(())
    }

    fn decode(&mut self, kind: u32, text: u32, result: u32) -> Result<()> {
        self.c.extend([NIL, LocalSet(result), Block(E)]);
        for &(tag, owner) in TAGS {
            self.c.extend([
                LocalGet(kind),
                I32Const(tag.into()),
                I32Eq,
                If(E),
                LocalGet(text),
            ]);
            match tag {
                b's' => {}
                b'c' => {
                    self.call(STR, "length", "()I")?;
                    self.c
                        .extend([I32Const(1), I32Ne, BrIf(1), LocalGet(text), I32Const(0)]);
                    self.call(STR, "charAt", "(I)C")?;
                    self.static_call(owner, "valueOf", "(C)Ljava/lang/Character;")?;
                }
                b'b' => {
                    self.literal("true");
                    self.call(STR, "equals", "(Ljava/lang/Object;)Z")?;
                    self.c.extend([LocalGet(text)]);
                    self.literal("false");
                    self.call(STR, "equals", "(Ljava/lang/Object;)Z")?;
                    self.c.extend([I32Or, I32Eqz, BrIf(1), LocalGet(text)]);
                    self.static_call(owner, "valueOf", "(Ljava/lang/String;)Ljava/lang/Boolean;")?;
                }
                _ => {
                    self.static_call(owner, "valueOf", &format!("(Ljava/lang/String;)L{owner};"))?
                }
            }
            self.c.extend([LocalSet(result), Br(1), End]);
        }
        self.c.push(End);
        Ok(())
    }

    pub(super) fn apply(&mut self) -> Result<Vec<ValType>> {
        const DATA: u32 = 2;
        const NAME: u32 = 3;
        const TEXT_VALUE: u32 = 4;
        const VALUE: u32 = 5;
        const POS: u32 = 6;
        const COLON: u32 = 7;
        const KIND: u32 = 8;
        self.get(0, SNAPSHOT, "attributes", TEXT)?;
        self.c.extend([
            LocalSet(DATA),
            I32Const(2),
            LocalSet(POS),
            Block(E),
            Loop(E),
            LocalGet(POS),
            LocalGet(DATA),
        ]);
        self.call(STR, "length", "()I")?;
        self.c.extend([I32GeU, BrIf(1)]);
        for local in [NAME, TEXT_VALUE] {
            if local == TEXT_VALUE {
                self.c.extend([LocalGet(DATA), LocalGet(POS)]);
                self.call(STR, "charAt", "(I)C")?;
                self.c.extend([
                    LocalSet(KIND),
                    LocalGet(POS),
                    I32Const(1),
                    I32Add,
                    LocalSet(POS),
                ]);
            }
            self.c.extend([LocalGet(DATA), I32Const(58), LocalGet(POS)]);
            self.call(STR, "indexOf", "(II)I")?;
            self.c.extend([
                LocalSet(COLON),
                LocalGet(DATA),
                LocalGet(COLON),
                I32Const(1),
                I32Add,
                LocalGet(COLON),
                I32Const(1),
                I32Add,
                LocalGet(DATA),
                LocalGet(POS),
                LocalGet(COLON),
            ]);
            self.call(STR, "substring", "(II)Ljava/lang/String;")?;
            self.static_call("java/lang/Integer", "parseInt", "(Ljava/lang/String;)I")?;
            self.c.extend([I32Add, LocalTee(POS)]);
            self.call(STR, "substring", "(II)Ljava/lang/String;")?;
            self.c.push(LocalSet(local));
        }
        self.c.push(Block(E));
        exceptions::open_catch(&mut self.c);
        self.decode(KIND, TEXT_VALUE, VALUE)?;
        self.c.push(Br(2));
        exceptions::close_catch(&mut self.c);
        let nfe = self.l.classes.load("java/lang/NumberFormatException")?;
        self.c.push(LocalTee(VALUE));
        self.l.type_test(nfe, &mut self.c);
        self.c.extend([
            I32Eqz,
            If(E),
            LocalGet(VALUE),
            Throw(TAG),
            End,
            NIL,
            LocalSet(VALUE),
            End,
            LocalGet(VALUE),
            RefIsNull,
            If(E),
        ]);
        self.warn()?;
        self.c
            .extend([Else, LocalGet(1), LocalGet(NAME), LocalGet(VALUE)]);
        self.call(
            SESSION,
            "setAttribute",
            "(Ljava/lang/String;Ljava/lang/Object;)V",
        )?;
        self.c.extend([End, Br(0), End, End]);
        let mut locals = vec![PAYLOAD; 4];
        locals.extend([ValType::I32; 3]);
        Ok(locals)
    }
}

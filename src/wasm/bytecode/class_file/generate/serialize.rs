//! Write the class body before freezing the pool. Attribute mappers can
//! intern additional constants while writing the tail.
use super::*;
mod modules;
const B: u32 = 4;
const ATTRS: u32 = 5;
const PARENT: u32 = 6;
const HEADER: u32 = 7;
const TAIL: u32 = 8;
const OUTPUT: u32 = 9;
const DATA: u32 = 10;
const LIST_LOCAL: u32 = 11;
const I: u32 = 12;
const COUNT: u32 = 13;
const TAG: u32 = 14;
const ITEM: u32 = 15;
const RAW: u32 = 16;
const MEMBER_INDEX: u32 = 17;
const MEMBER_COUNT: u32 = 18;
const MEMBER_ATTRS: u32 = 19;
const CLASS_INDEX: u32 = 20;
const CLASS_COUNT: u32 = 21;
const ATTR_COUNT_OFFSET: u32 = 22;
const LENGTH_OFFSET: u32 = 23;
const ROW: u32 = 24;
const RECORD_OFFSET: u32 = 28;
const BAOS: Builtin = Builtin::Document(documents::Class::ByteArrayOutput);
const DOS: Builtin = Builtin::DataOutputStream;
const LIST_TYPE: Builtin = Builtin::Collections(Collection::List);
const INDEX: &str = "(Ljava/lang/classfile/constantpool/PoolEntry;)V";

pub(super) fn build<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let b = l.builtin_instance(DirectBuilder.builtin());
    let buf = l.builtin_instance(Buffer.builtin());
    let bytes = l.classes.load("[B")?;
    for local in 1..=3 {
        nonnull(local, l, c);
    }
    let (ty, ctor) =
        collections::constructor(id, Builtin::Collections(Collection::ArrayList), "()V", l)?;
    c.extend([
        LocalGet(2),
        LocalGet(1),
        call(ClassEntry.builtin(), "name", UTF8, l)?,
        call(CPB, "classEntry", CLASS_UTF, l)?,
        LocalSet(1),
        StructNewDefault(ty),
        LocalTee(ATTRS),
        Call(ctor),
        LocalGet(2),
        I32Const(abi::LATEST_MAJOR),
        I32Const(0),
        I32Const(0x21),
        RefNull(NULL_REF),
        RefNull(NULL_REF),
        LocalGet(ATTRS),
        StructNewDefault(ty),
        LocalTee(LIST_LOCAL),
        Call(ctor),
        LocalGet(LIST_LOCAL),
        StructNewDefault(ty),
        LocalTee(LIST_LOCAL),
        Call(ctor),
        LocalGet(LIST_LOCAL),
    ]);
    options::build_flags(l, c);
    c.push(LocalGet(1)); // this_class for full stack map frames
    field(l.builtin_instance(Context.builtin()), options::HIERARCHY_SLOT, 0, c);
    c.extend([
        StructNew(b),
        LocalSet(B),
        LocalGet(3),
        LocalGet(B),
        call(
            Builtin::Sam(sam::CONSUMER),
            "accept",
            "(Ljava/lang/Object;)V",
            l,
        )?,
    ]);
    field(b, 4, B, c);
    c.extend([LocalTee(PARENT), RefIsNull, If(E)]);
    field(b, 3, B, c);
    c.extend([
        I32Const(0x8000),
        I32And,
        LocalGet(1),
        call(ClassEntry.builtin(), "asInternalName", TEXT, l)?,
        Call(word("java/lang/Object", l)),
        Call(l.string_equals()),
        I32Or,
        I32Eqz,
        If(E),
        LocalGet(2),
        LocalGet(2),
        Call(word("java/lang/Object", l)),
        call(CPB, "utf8Entry", UTF_FACTORY, l)?,
        call(CPB, "classEntry", CLASS_UTF, l)?,
        LocalSet(PARENT),
        End,
        End,
    ]);
    for local in [HEADER, TAIL] {
        c.extend([
            LocalGet(2),
            I32Const(256),
            ArrayNewDefault(bytes),
            I32Const(0),
            StructNew(buf),
            LocalSet(local),
        ]);
    }
    let w = Buffer.builtin();
    let u2 = call(w, "writeU2", "(I)V", l)?;
    c.push(LocalGet(HEADER));
    field(b, 3, B, c);
    c.extend([
        u2.clone(),
        LocalGet(HEADER),
        LocalGet(1),
        call(w, "writeIndex", INDEX, l)?,
        LocalGet(HEADER),
        LocalGet(PARENT),
        call(w, "writeIndexOrZero", INDEX, l)?,
    ]);
    field(b, 5, B, c);
    c.extend([
        LocalTee(LIST_LOCAL),
        RefIsNull,
        If(E),
        LocalGet(HEADER),
        I32Const(0),
        u2.clone(),
        Else,
    ]);
    list_start(HEADER, LIST_LOCAL, l, c)?;
    c.extend([
        LocalGet(HEADER),
        LocalGet(ITEM),
        call(w, "writeIndex", INDEX, l)?,
    ]);
    code::end(I, c);
    c.push(End);
    for (slot, kind) in [
        (FIELD_LIST, DirectFieldBuilder),
        (METHOD_LIST, DirectMethodBuilder),
    ] {
        let member = l.builtin_instance(kind.builtin());
        field(b, slot, B, c);
        c.push(LocalSet(LIST_LOCAL));
        list_start(TAIL, LIST_LOCAL, l, c)?;
        c.push(LocalGet(TAIL));
        field(member, 3, ITEM, c);
        c.push(u2.clone());
        for name_or_type in [1, 2] {
            c.push(LocalGet(TAIL));
            field(member, name_or_type, ITEM, c);
            c.push(call(w, "writeIndex", INDEX, l)?);
        }
        field(member, 4, ITEM, c);
        member_attributes(l, c)?;
        code::end(I, c);
    }
    c.extend([
        LocalGet(TAIL),
        call(w, "size", "()I", l)?,
        LocalSet(ATTR_COUNT_OFFSET),
    ]);
    list_start(TAIL, ATTRS, l, c)?;
    let record = l
        .classes
        .load_builtin(AttributeType(Kind::Record).builtin());
    c.push(LocalGet(ITEM));
    l.type_test(record, c);
    c.push(If(E));
    record_attribute(l, c)?;
    c.push(Else);
    attribute(l, c)?;
    c.push(End);
    code::end(I, c);

    bootstrap_methods(l, c)?;

    let (out, new_out) = collections::constructor(id, BAOS, "()V", l)?;
    let (data, new_data) = collections::constructor(id, DOS, "(Ljava/io/OutputStream;)V", l)?;
    c.extend([
        StructNewDefault(out),
        LocalTee(OUTPUT),
        Call(new_out),
        StructNewDefault(data),
        LocalTee(DATA),
        LocalGet(OUTPUT),
        Call(new_data),
        LocalGet(DATA),
        I32Const(0xcafebabeu32 as i32),
        call(DOS, "writeInt", "(I)V", l)?,
    ]);
    for slot in [2, 1] {
        c.push(LocalGet(DATA));
        field(b, slot, B, c);
        c.push(call(DOS, "writeShort", "(I)V", l)?);
    }
    pool(l, c)?;
    for local in [HEADER, TAIL] {
        c.push(LocalGet(OUTPUT));
        field(buf, writer::BYTES, local, c);
        c.push(I32Const(0));
        field(buf, writer::SIZE, local, c);
        c.push(call(BAOS, "write", "([BII)V", l)?);
    }
    c.extend([LocalGet(OUTPUT), call(BAOS, "toByteArray", "()[B", l)?]);
    Ok(vec![
        PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT, INT, INT,
        PAYLOAD, PAYLOAD, INT, INT, PAYLOAD, INT, INT, INT, INT, PAYLOAD, PAYLOAD, INT, INT, INT,
    ])
}

// Fields, methods and record components all end with an attribute table.
// Consume the list on the operand stack and preserve the enclosing cursor.
fn member_attributes<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalSet(MEMBER_ATTRS),
        LocalGet(I),
        LocalSet(MEMBER_INDEX),
        LocalGet(COUNT),
        LocalSet(MEMBER_COUNT),
    ]);
    list_start(TAIL, MEMBER_ATTRS, l, c)?;
    attribute(l, c)?;
    code::end(I, c);
    c.extend([
        LocalGet(MEMBER_INDEX),
        LocalSet(I),
        LocalGet(MEMBER_COUNT),
        LocalSet(COUNT),
    ]);
    Ok(())
}

fn record_attribute<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let w = Buffer.builtin();
    let size = call(w, "size", "()I", l)?;
    entry(ITEM, Attribute.builtin(), "attributeName", UTF8, l, c)?;
    // Preserve the outer cursor on the stack. Nested attributes may use
    // LENGTH_OFFSET, so the record needs an independent patch position.
    c.extend([
        LocalGet(I),
        LocalGet(COUNT),
        LocalGet(TAIL),
        size.clone(),
        LocalSet(RECORD_OFFSET),
        LocalGet(TAIL),
        I32Const(0),
        call(w, "writeInt", "(I)V", l)?,
        LocalGet(ITEM),
        call(AttributeType(Kind::Record).builtin(), "components", LIST, l)?,
        LocalSet(LIST_LOCAL),
    ]);
    list_start(TAIL, LIST_LOCAL, l, c)?;
    let component = RecordComponentInfo.builtin();
    for name in ["name", "descriptor"] {
        entry(ITEM, component, name, UTF8, l, c)?;
    }
    c.extend([
        LocalGet(ITEM),
        call(AttributedElement.builtin(), "attributes", LIST, l)?,
    ]);
    member_attributes(l, c)?;
    code::end(I, c);
    c.extend([
        LocalGet(TAIL),
        LocalGet(RECORD_OFFSET),
        I32Const(4),
        LocalGet(TAIL),
        size,
        LocalGet(RECORD_OFFSET),
        I32Sub,
        I32Const(4),
        I32Sub,
        call(w, "patchInt", "(III)V", l)?,
        LocalSet(COUNT),
        LocalSet(I),
    ]);
    Ok(())
}

fn list_start<R: Read + Seek>(buf: u32, list: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalGet(list),
        call(LIST_TYPE, "size", "()I", l)?,
        LocalSet(COUNT),
    ]);
    check_count(COUNT, l, c);
    c.extend([
        LocalGet(buf),
        LocalGet(COUNT),
        call(Buffer.builtin(), "writeU2", "(I)V", l)?,
    ]);
    code::start(I, COUNT, c);
    c.extend([
        LocalGet(list),
        LocalGet(I),
        call(LIST_TYPE, "get", "(I)Ljava/lang/Object;", l)?,
        LocalSet(ITEM),
    ]);
    Ok(())
}

fn check_count<R: Read + Seek>(count: u32, l: &mut Linker<R>, c: &mut Code) {
    c.extend([LocalGet(count), I32Const(65535), I32GtU, If(E)]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(End);
}

fn entry<R: Read + Seek>(
    local: u32,
    owner: Builtin,
    getter: &str,
    desc: &str,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        LocalGet(TAIL),
        LocalGet(local),
        call(owner, getter, desc, l)?,
    ]);
    if desc == OPTIONAL {
        c.extend([
            RefNull(NULL_REF),
            call(
                Builtin::Http(http::Class::Optional),
                "orElse",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                l,
            )?,
            call(Buffer.builtin(), "writeIndexOrZero", INDEX, l)?,
        ]);
    } else {
        c.push(call(Buffer.builtin(), "writeIndex", INDEX, l)?);
    }
    Ok(())
}

// Both tables contain optional pool references represented by index zero.
// MethodParameters uses a u1 count, InnerClasses uses a u2 count.
fn info_table<R: Read + Seek>(
    params: bool,
    attr: Builtin,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let w = Buffer.builtin();
    let (getter, info, count_width, row_width) = if params {
        ("parameters", MethodParameterInfo.builtin(), 1, 4)
    } else {
        ("classes", InnerClassInfo.builtin(), 2, 8)
    };
    c.extend([
        LocalGet(ITEM),
        call(attr, getter, LIST, l)?,
        LocalTee(RAW),
        call(LIST_TYPE, "size", "()I", l)?,
        LocalTee(CLASS_COUNT),
        I32Const(row_width),
        I32Mul,
        I32Const(count_width),
        I32Add,
        call(w, "writeInt", "(I)V", l)?,
        LocalGet(TAIL),
        LocalGet(CLASS_COUNT),
        call(w, if params { "writeU1" } else { "writeU2" }, "(I)V", l)?,
    ]);
    code::start(CLASS_INDEX, CLASS_COUNT, c);
    c.extend([
        LocalGet(RAW),
        LocalGet(CLASS_INDEX),
        call(LIST_TYPE, "get", "(I)Ljava/lang/Object;", l)?,
        LocalSet(ROW),
    ]);
    if params {
        entry(ROW, info, "name", OPTIONAL, l, c)?;
    } else {
        entry(ROW, info, "innerClass", ENTRY, l, c)?;
        entry(ROW, info, "outerClass", OPTIONAL, l, c)?;
        entry(ROW, info, "innerName", OPTIONAL, l, c)?;
    }
    c.extend([
        LocalGet(TAIL),
        LocalGet(ROW),
        call(info, "flagsMask", "()I", l)?,
        call(w, "writeU2", "(I)V", l)?,
    ]);
    code::end(CLASS_INDEX, c);
    Ok(())
}

fn attribute<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let w = Buffer.builtin();
    let custom = l.classes.load_builtin(CustomAttribute.builtin());
    c.extend([Block(E), LocalGet(ITEM)]);
    l.type_test(custom, c);
    c.extend([
        If(E),
        LocalGet(ITEM),
        call(Attribute.builtin(), "attributeMapper", MAPPER, l)?,
        LocalGet(TAIL),
        LocalGet(ITEM),
        call(
            AttributeMapper.builtin(),
            "writeAttribute",
            "(Ljava/lang/classfile/BufWriter;Ljava/lang/classfile/Attribute;)V",
            l,
        )?,
        Br(1),
        End,
        LocalGet(TAIL),
        LocalGet(ITEM),
        call(Attribute.builtin(), "attributeName", UTF8, l)?,
        call(w, "writeIndex", INDEX, l)?,
    ]);
    let generated = l.classes.load_builtin(GeneratedCode.builtin());
    c.extend([
        LocalGet(ITEM),
        RefTestNonNull(HeapType::Concrete(generated)),
        If(E),
    ]);
    body::write(TAIL, B, ITEM, RAW, l, c)?;
    c.extend([Br(1), End]);
    transform::copy_code(ITEM, TAIL, RAW, l, c)?;
    modules::write(l, c)?;
    annotation_writer::attributes(
        ITEM,
        TAIL,
        LENGTH_OFFSET,
        RAW,
        CLASS_INDEX,
        CLASS_COUNT,
        l,
        c,
    )?;
    for kind in [
        Kind::ModuleMainClass,
        Kind::ModuleTarget,
        Kind::ModulePackages,
        Kind::ConstantValue,
        Kind::NestHost,
        Kind::NestMembers,
        Kind::PermittedSubclasses,
        Kind::Exceptions,
        Kind::SourceFile,
        Kind::SourceID,
        Kind::CompilationID,
        Kind::InnerClasses,
        Kind::EnclosingMethod,
        Kind::MethodParameters,
        Kind::Signature,
        Kind::Synthetic,
        Kind::Deprecated,
        Kind::Unknown,
        Kind::SourceDebugExtension,
    ] {
        let a = AttributeType(kind).builtin();
        let ty = l.classes.load_builtin(a);
        c.push(LocalGet(ITEM));
        l.type_test(ty, c);
        c.extend([If(E), LocalGet(TAIL)]);
        let length = call(w, "writeInt", "(I)V", l)?;
        match kind {
            Kind::EnclosingMethod => {
                c.extend([I32Const(4), length]);
                entry(ITEM, a, "enclosingClass", ENTRY, l, c)?;
                entry(ITEM, a, "enclosingMethod", OPTIONAL, l, c)?;
            }
            Kind::MethodParameters | Kind::InnerClasses => {
                info_table(matches!(kind, Kind::MethodParameters), a, l, c)?;
            }
            Kind::Exceptions
            | Kind::NestMembers
            | Kind::PermittedSubclasses
            | Kind::ModulePackages => {
                let getter = match kind {
                    Kind::Exceptions => "exceptions",
                    Kind::ModulePackages => "packages",
                    Kind::NestMembers => "nestMembers",
                    _ => "permittedSubclasses",
                };
                c.extend([
                    LocalGet(ITEM),
                    call(a, getter, LIST, l)?,
                    LocalTee(RAW),
                    call(LIST_TYPE, "size", "()I", l)?,
                    LocalSet(CLASS_COUNT),
                ]);
                check_count(CLASS_COUNT, l, c);
                c.extend([
                    LocalGet(CLASS_COUNT),
                    I32Const(1),
                    I32Add,
                    I32Const(2),
                    I32Mul,
                    length,
                    LocalGet(TAIL),
                    LocalGet(CLASS_COUNT),
                    call(w, "writeU2", "(I)V", l)?,
                ]);
                code::start(CLASS_INDEX, CLASS_COUNT, c);
                c.extend([
                    LocalGet(TAIL),
                    LocalGet(RAW),
                    LocalGet(CLASS_INDEX),
                    call(LIST_TYPE, "get", "(I)Ljava/lang/Object;", l)?,
                    call(w, "writeIndex", INDEX, l)?,
                ]);
                code::end(CLASS_INDEX, c);
            }
            Kind::ConstantValue
            | Kind::NestHost
            | Kind::SourceFile
            | Kind::SourceID
            | Kind::CompilationID
            | Kind::Signature
            | Kind::ModuleMainClass
            | Kind::ModuleTarget => {
                let (getter, desc) = match kind {
                    Kind::ConstantValue => (
                        "constant",
                        "()Ljava/lang/classfile/constantpool/ConstantValueEntry;",
                    ),
                    Kind::NestHost => ("nestHost", ENTRY),
                    Kind::ModuleMainClass => ("mainClass", ENTRY),
                    Kind::ModuleTarget => ("targetPlatform", UTF8),
                    Kind::SourceFile => ("sourceFile", UTF8),
                    Kind::SourceID => ("sourceId", UTF8),
                    Kind::CompilationID => ("compilationId", UTF8),
                    _ => ("signature", UTF8),
                };
                c.extend([
                    I32Const(2),
                    length,
                    LocalGet(TAIL),
                    LocalGet(ITEM),
                    call(a, getter, desc, l)?,
                    call(w, "writeIndex", INDEX, l)?,
                ]);
            }
            Kind::Unknown | Kind::SourceDebugExtension => c.extend([
                LocalGet(ITEM),
                call(a, "contents", "()[B", l)?,
                LocalTee(RAW),
                cast(l.classes.load("[B")?),
                ArrayLen,
                length,
                LocalGet(TAIL),
                LocalGet(RAW),
                call(w, "writeBytes", "([B)V", l)?,
            ]),
            _ => c.extend([I32Const(0), length]),
        }
        c.extend([Br(1), End]);
    }
    throw(Builtin::UnsupportedOperationException, l, c);
    c.push(End);
    Ok(())
}

// The last attribute mapper can still add bootstrap entries. Append the
// table once all callbacks have completed and patch the class attribute count.
fn bootstrap_methods<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let w = Buffer.builtin();
    let bsm = Builtin::MemberEntry(M::BootstrapMethodEntry);
    let size = call(w, "size", "()I", l)?;
    let patch = call(w, "patchInt", "(III)V", l)?;
    let index = call(w, "writeIndex", INDEX, l)?;
    c.extend([
        LocalGet(2),
        call(CP, "bootstrapMethodCount", "()I", l)?,
        LocalTee(CLASS_COUNT),
        If(E),
    ]);
    check_count(CLASS_COUNT, l, c);
    c.extend([LocalGet(COUNT), I32Const(1), I32Add, LocalSet(COUNT)]);
    check_count(COUNT, l, c);
    c.extend([
        LocalGet(TAIL),
        LocalGet(ATTR_COUNT_OFFSET),
        I32Const(2),
        LocalGet(COUNT),
        patch.clone(),
        LocalGet(TAIL),
        LocalGet(2),
        Call(word("BootstrapMethods", l)),
        call(CPB, "utf8Entry", UTF_FACTORY, l)?,
        index.clone(),
        LocalGet(TAIL),
        size.clone(),
        LocalSet(LENGTH_OFFSET),
        LocalGet(TAIL),
        I32Const(0),
        call(w, "writeInt", "(I)V", l)?,
        LocalGet(TAIL),
        LocalGet(CLASS_COUNT),
        call(w, "writeU2", "(I)V", l)?,
    ]);
    code::start(CLASS_INDEX, CLASS_COUNT, c);
    c.extend([
        LocalGet(2),
        LocalGet(CLASS_INDEX),
        call(
            CP,
            "bootstrapMethodEntry",
            "(I)Ljava/lang/classfile/BootstrapMethodEntry;",
            l,
        )?,
        LocalSet(RAW),
        LocalGet(TAIL),
        LocalGet(RAW),
        call(
            bsm,
            "bootstrapMethod",
            "()Ljava/lang/classfile/constantpool/MethodHandleEntry;",
            l,
        )?,
        index.clone(),
        LocalGet(RAW),
        call(bsm, "arguments", LIST, l)?,
        LocalSet(LIST_LOCAL),
    ]);
    list_start(TAIL, LIST_LOCAL, l, c)?;
    c.extend([LocalGet(TAIL), LocalGet(ITEM), index]);
    code::end(I, c);
    code::end(CLASS_INDEX, c);
    c.extend([
        LocalGet(TAIL),
        LocalGet(LENGTH_OFFSET),
        I32Const(4),
        LocalGet(TAIL),
        size,
        LocalGet(LENGTH_OFFSET),
        I32Sub,
        I32Const(4),
        I32Sub,
        patch,
        End,
    ]);
    Ok(())
}

fn pool<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let entry = PoolEntry.builtin();
    c.extend([LocalGet(2), call(CP, "size", "()I", l)?, LocalSet(COUNT)]);
    check_count(COUNT, l, c);
    c.extend([
        LocalGet(DATA),
        LocalGet(COUNT),
        call(DOS, "writeShort", "(I)V", l)?,
        I32Const(1),
        LocalSet(I),
        Block(E),
        Loop(E),
        LocalGet(I),
        LocalGet(COUNT),
        I32GeU,
        BrIf(1),
        LocalGet(2),
        LocalGet(I),
        call(
            CP,
            "entryByIndex",
            "(I)Ljava/lang/classfile/constantpool/PoolEntry;",
            l,
        )?,
        LocalSet(ITEM),
        LocalGet(DATA),
        LocalGet(ITEM),
        call(entry, "tag", "()I", l)?,
        LocalTee(TAG),
        call(DOS, "writeByte", "(I)V", l)?,
        Block(E),
    ]);
    for &(tag, kind) in parsed_pool::TYPES {
        let (name, desc, refs) = match tag {
            1 => ("writeUTF", "(Ljava/lang/String;)V", 0),
            3 => ("writeInt", "(I)V", 0),
            4 => ("writeFloat", "(F)V", 0),
            5 => ("writeLong", "(J)V", 0),
            6 => ("writeDouble", "(D)V", 0),
            7 | 8 | 16 | 19 | 20 => ("", "", 1),
            9..=12 => ("", "", 2),
            15 => ("writeByte", "(I)V", 1),
            17 | 18 => ("", "", 1),
            _ => continue,
        };
        let ty = l.classes.load_builtin(Builtin::MemberEntry(kind));
        c.extend([LocalGet(TAG), I32Const(tag), I32Eq, If(E)]);
        if matches!(tag, 17 | 18) {
            // bootstrap_method_attr_index is zero-based, unlike the
            // name_and_type_index that follows it.
            c.push(LocalGet(DATA));
            field(ty, 3, ITEM, c);
            c.push(call(DOS, "writeShort", "(I)V", l)?);
        }
        if !name.is_empty() {
            c.push(LocalGet(DATA));
            field(ty, 0, ITEM, c);
            c.push(call(DOS, name, desc, l)?);
        }
        for slot in 0..refs {
            c.push(LocalGet(DATA));
            field(ty, slot + u32::from(tag == 15), ITEM, c);
            c.extend([
                call(entry, "index", "()I", l)?,
                call(DOS, "writeShort", "(I)V", l)?,
            ]);
        }
        c.extend([Br(1), End]);
    }
    throw(Builtin::UnsupportedOperationException, l, c);
    c.extend([
        End,
        LocalGet(I),
        LocalGet(ITEM),
        call(entry, "width", "()I", l)?,
        I32Add,
        LocalSet(I),
        Br(0),
        End,
        End,
    ]);
    Ok(())
}

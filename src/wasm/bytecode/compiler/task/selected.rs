//! Discover -m inputs at call time through the application's JavaFileManager.
use super::*;
use crate::wasm::bytecode::streams;
use W::*;

const EMPTY: BlockType = BlockType::Empty;
const SET: Builtin = Builtin::Collections(collections::Class::LinkedHashSet);
const LOCATION: Builtin = Builtin::Compiler(StandardLocation);
const KIND: Builtin = Builtin::Compiler(JavaFileKind);
const LIST: &str = "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;Ljava/util/Set;Z)Ljava/lang/Iterable;";
const INFER: &str =
    "(Ljavax/tools/JavaFileManager$Location;Ljavax/tools/JavaFileObject;)Ljava/lang/String;";
const INPUT: &str = "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;Ljavax/tools/JavaFileObject$Kind;)Ljavax/tools/JavaFileObject;";
const BY_NAME: &str = "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;)Ljavax/tools/JavaFileManager$Location;";

// These locals are scratch space before Call::sources snapshots the expanded
// input list. None carries state into compilation.
const MANAGER_LOCAL: u32 = super::Call::SOURCE_UNITS;
const NAMES: u32 = super::Call::TEXTS;
const UNITS_SET: u32 = super::Call::UNIT;
const NAME: u32 = super::Call::MESSAGE;
const NAMES_ITER: u32 = super::Call::BYTECODE;
const FILES: u32 = super::Call::STREAM;
const FILES_ITER: u32 = super::Call::EXCEPTION;
const SOURCE_LOC: u32 = super::Call::LOCATION_PATHS;
const OUTPUT_LOC: u32 = super::Call::DESTINATION;
const SOURCE: u32 = super::Call::FILE_NAME;
const OUTPUT: u32 = super::Call::MODULE_PATHS;

pub(super) fn expand<R: Read + Seek>(
    task: &super::Call,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let iterator = Iteration::new(l)?;
    let boolean = l.wrapper_factory(Primitive::Boolean);
    let location = l.classes.load_builtin(LOCATION);
    let kind = l.classes.load_builtin(KIND);
    let set = l.builtin_instance(SET);
    let init = file_objects::constructor(SET, "()V", OBJECT, l)?;
    let arrays = Builtin::Streams(streams::Class::Arrays);
    let as_list = static_call(arrays, "asList", "([Ljava/lang/Object;)Ljava/util/List;", l)?;
    let lookup = virtual_call(FILE_MANAGER, "getLocationForModule", BY_NAME, l)?;
    let modified = virtual_call(FILE, "getLastModified", "()J", l)?;
    field(task.task, MODULE_NAMES, 0, c);
    c.extend([
        LocalTee(NAMES),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        Call(l.initialize(location)),
        Call(l.initialize(kind)),
    ]);
    field(task.task, MANAGER, 0, c);
    c.push(LocalSet(MANAGER_LOCAL));
    for name in ["CLASS_OUTPUT", "MODULE_SOURCE_PATH"] {
        c.extend([
            LocalGet(MANAGER_LOCAL),
            GlobalGet(l.object_constant(LOCATION, name).index),
            Call(virtual_call(
                FILE_MANAGER,
                "hasLocation",
                "(Ljavax/tools/JavaFileManager$Location;)Z",
                l,
            )?),
            I32Eqz,
            If(EMPTY),
            I32Const(0),
            Call(boolean),
            Return,
            End,
        ]);
    }
    c.extend([
        StructNewDefault(set),
        LocalTee(UNITS_SET),
        Call(init),
        LocalGet(UNITS_SET),
    ]);
    field(task.task, UNITS, 0, c);
    c.extend([
        Call(as_list),
        Call(virtual_call(SET, "addAll", "(Ljava/util/Collection;)Z", l)?),
        Drop,
        LocalGet(NAMES),
        Call(concat::word(",", l)),
        Call(virtual_call(
            Builtin::String,
            "split",
            "(Ljava/lang/String;)[Ljava/lang/String;",
            l,
        )?),
        Call(as_list),
        LocalSet(NAMES),
    ]);
    iterator.begin(NAMES, NAMES_ITER, c);
    c.push(LocalSet(NAME));
    for (name, local) in [
        ("MODULE_SOURCE_PATH", SOURCE_LOC),
        ("CLASS_OUTPUT", OUTPUT_LOC),
    ] {
        c.extend([
            LocalGet(MANAGER_LOCAL),
            GlobalGet(l.object_constant(LOCATION, name).index),
            LocalGet(NAME),
            Call(lookup),
            LocalTee(local),
            RefIsNull,
            If(EMPTY),
            I32Const(0),
            Call(boolean),
            Return,
            End,
        ]);
    }
    let singleton = static_call(
        Builtin::Collections(collections::Class::Collections),
        "singleton",
        "(Ljava/lang/Object;)Ljava/util/Set;",
        l,
    )?;
    c.extend([
        LocalGet(MANAGER_LOCAL),
        LocalGet(SOURCE_LOC),
        Call(concat::word("", l)),
        GlobalGet(l.object_constant(KIND, "SOURCE").index),
        Call(singleton),
        I32Const(1),
        Call(virtual_call(FILE_MANAGER, "list", LIST, l)?),
        LocalSet(FILES),
    ]);
    iterator.begin(FILES, FILES_ITER, c);
    c.extend([
        LocalSet(SOURCE),
        LocalGet(MANAGER_LOCAL),
        LocalGet(OUTPUT_LOC),
        LocalGet(MANAGER_LOCAL),
        LocalGet(SOURCE_LOC),
        LocalGet(SOURCE),
        Call(virtual_call(FILE_MANAGER, "inferBinaryName", INFER, l)?),
        GlobalGet(l.object_constant(KIND, "CLASS").index),
        Call(virtual_call(FILE_MANAGER, "getJavaFileForInput", INPUT, l)?),
        LocalTee(OUTPUT),
        RefIsNull,
        If(BlockType::Result(ValType::I32)),
        I32Const(1),
        Else,
        LocalGet(OUTPUT),
        Call(modified),
        LocalGet(SOURCE),
        Call(modified),
        I64LtS,
        End,
        If(EMPTY),
        LocalGet(UNITS_SET),
        LocalGet(SOURCE),
        Call(virtual_call(SET, "add", "(Ljava/lang/Object;)Z", l)?),
        Drop,
        End,
    ]);
    iterator.finish(c);
    iterator.finish(c);
    c.extend([
        LocalGet(UNITS_SET),
        Call(virtual_call(SET, "isEmpty", "()Z", l)?),
        If(EMPTY),
        I32Const(1),
        Call(boolean),
        Return,
        End,
        LocalGet(0),
        cast(task.task),
        LocalGet(UNITS_SET),
        Call(virtual_call(SET, "toArray", "()[Ljava/lang/Object;", l)?),
        StructSet {
            struct_type_index: task.task,
            field_index: UNITS,
        },
    ]);
    for local in [SOURCE_LOC, OUTPUT_LOC, OUTPUT] {
        c.extend([RefNull(NULL_REF), LocalSet(local)]);
    }
    c.push(End);
    Ok(())
}

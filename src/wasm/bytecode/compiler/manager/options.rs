//! File manager options consumed directly or through ForwardingJavaFileManager.
use super::*;
use crate::wasm::{archive_runtime::filesystem::PATH_SEPARATOR, bytecode::documents::throw};
use W::*;

const PATH_OPTIONS: &[(&str, &str)] = &[
    ("-cp", "CLASS_PATH"),
    ("-classpath", "CLASS_PATH"),
    ("--class-path", "CLASS_PATH"),
    ("-sourcepath", "SOURCE_PATH"),
    ("--source-path", "SOURCE_PATH"),
    ("-processorpath", "ANNOTATION_PROCESSOR_PATH"),
    ("--processor-path", "ANNOTATION_PROCESSOR_PATH"),
    (
        "--processor-module-path",
        "ANNOTATION_PROCESSOR_MODULE_PATH",
    ),
    ("-p", "MODULE_PATH"),
    ("--module-path", "MODULE_PATH"),
    ("--module-source-path", "MODULE_SOURCE_PATH"),
    ("--patch-module", "PATCH_MODULE_PATH"),
    ("--upgrade-module-path", "UPGRADE_MODULE_PATH"),
    ("-bootclasspath", "PLATFORM_CLASS_PATH"),
    ("--boot-class-path", "PLATFORM_CLASS_PATH"),
    ("-d", "CLASS_OUTPUT"),
    ("-s", "SOURCE_OUTPUT"),
    ("-h", "NATIVE_HEADER_OUTPUT"),
];

const ARG: u32 = 3;
const RESULT: u32 = 4;
const ITEM: u32 = 5;
const FACTORY_TMP: u32 = 6;
const INDEX: u32 = 7;
const PREFIX: u32 = 8;
const EMPTY: BlockType = BlockType::Empty;

pub(super) fn emit<R: Read + Seek>(
    handle: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    let standard = Builtin::Compiler(StandardLocation);
    if handle {
        let ty = l.classes.load_builtin(standard);
        c.extend([Call(l.initialize(ty)), Block(EMPTY)]);
    }
    let paths = PATH_OPTIONS
        .iter()
        .map(|&(flag, location)| (flag, Some(location)));
    for (flag, location) in paths.chain([("-encoding", None), ("--multi-release", None)]) {
        if l.classes.target_release() < 9 && (flag.starts_with("--") || flag == "-p") {
            continue;
        }
        c.extend([
            LocalGet(1),
            Call(concat::word(flag, l)),
            Call(l.string_equals()),
        ]);
        if flag.starts_with("--") {
            c.extend([
                LocalGet(1),
                Call(concat::word(&format!("{flag}="), l)),
                Call(virtual_call(
                    Builtin::String,
                    "startsWith",
                    "(Ljava/lang/String;)Z",
                    l,
                )?),
                I32Or,
            ]);
        }
        c.push(If(EMPTY));
        if handle {
            if flag.starts_with("--") {
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(Builtin::String, "length", "()I", l)?),
                    I32Const(flag.len() as i32),
                    I32GtS,
                    If(EMPTY),
                    LocalGet(1),
                    I32Const(flag.len() as i32 + 1),
                    Call(virtual_call(
                        Builtin::String,
                        "substring",
                        "(I)Ljava/lang/String;",
                        l,
                    )?),
                    LocalSet(ARG),
                    End,
                ]);
            }
            // The option string is no longer needed. Use the same location
            // slot as setLocation so module cache invalidation is shared.
            if let Some(location) = location {
                c.extend([
                    GlobalGet(l.object_constant(standard, location).index),
                    LocalSet(1),
                ]);
            } else {
                c.extend([
                    I32Const(if flag == "-encoding" { 1 } else { 2 }),
                    LocalSet(INDEX),
                ]);
            }
            c.push(Br(1));
        } else {
            c.extend([I32Const(1), Return]);
        }
        c.push(End);
    }
    if !handle {
        c.push(I32Const(-1));
        return Ok(vec![]);
    }
    let iterator = Builtin::Collections(collections::Class::Iterator);
    c.extend([
        I32Const(0),
        Return,
        End,
        LocalGet(ARG),
        RefIsNull,
        If(EMPTY),
    ]);
    nonnull(2, l, c);
    c.extend([
        LocalGet(2),
        Call(virtual_call(iterator, "hasNext", "()Z", l)?),
        I32Eqz,
        If(EMPTY),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([
        End,
        LocalGet(2),
        Call(virtual_call(iterator, "next", "()Ljava/lang/Object;", l)?),
        LocalSet(ARG),
        Else,
        LocalGet(ARG),
        Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        If(EMPTY),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([End, End]);
    nonnull(ARG, l, c);
    // INDEX is zero for a path argument and is then reused as the path cursor.
    let manager = l.classes.load_builtin(MANAGER);
    let charset = Builtin::Document(crate::wasm::bytecode::documents::Class::Charset);
    c.extend([
        LocalGet(INDEX),
        I32Const(1),
        I32Eq,
        If(EMPTY),
        LocalGet(0),
        RefCastNonNull(HeapType::Concrete(manager)),
        LocalGet(ARG),
        Call(static_call(
            charset,
            "forName",
            "(Ljava/lang/String;)Ljava/nio/charset/Charset;",
            l,
        )?),
        StructSet {
            struct_type_index: manager,
            field_index: CHARSET,
        },
        I32Const(1),
        Return,
        End,
    ]);
    if l.classes.target_release() >= 9 {
        let int = Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Int);
        c.extend([
            LocalGet(INDEX),
            I32Const(2),
            I32Eq,
            If(EMPTY),
            LocalGet(0),
            RefCastNonNull(HeapType::Concrete(manager)),
            LocalGet(ARG),
            Call(concat::word("runtime", l)),
            Call(l.string_equals()),
            If(BlockType::Result(ValType::I32)),
            I32Const(i32::from(l.classes.target_release())),
            Else,
            LocalGet(ARG),
            Call(concat::word("[1-9][0-9]*", l)),
            Call(virtual_call(
                Builtin::String,
                "matches",
                "(Ljava/lang/String;)Z",
                l,
            )?),
            If(BlockType::Result(ValType::I32)),
            LocalGet(ARG),
            Call(static_call(int, "parseInt", "(Ljava/lang/String;)I", l)?),
            Else,
            // Defer the exception until a multi-release archive is opened.
            I32Const(0),
            End,
            End,
            StructSet {
                struct_type_index: manager,
                field_index: JAR_RELEASE,
            },
            I32Const(1),
            Return,
            End,
        ]);
    }
    if l.classes.target_release() == 8 {
        // Consume the operand even when the cached locations take precedence.
        field(manager, LOCATIONS_INITIALIZED, 0, c);
        c.extend([If(EMPTY), I32Const(1), Return, End]);
    }
    let list = ListBuilder::new(l)?;
    list.allocate(RESULT, c);
    // The iterator has been consumed. Preserve the unmodified option for
    // module-specific paths, which use Paths.get rather than PathFactory.
    c.extend([LocalGet(ARG), LocalSet(2), Block(EMPTY)]);
    if l.classes.target_release() >= 9 {
        c.extend([
            LocalGet(1),
            GlobalGet(l.object_constant(standard, "PATCH_MODULE_PATH").index),
            RefEq,
            If(EMPTY),
        ]);
        prepare_patch(&list, l, c)?;
        c.extend([
            End,
            LocalGet(1),
            GlobalGet(l.object_constant(standard, "MODULE_SOURCE_PATH").index),
            RefEq,
            If(EMPTY),
            LocalGet(ARG),
            Call(concat::word("[a-zA-Z0-9$_.]+=.*", l)),
            Call(virtual_call(
                Builtin::String,
                "matches",
                "(Ljava/lang/String;)Z",
                l,
            )?),
            BrIf(1),
            End,
        ]);
    }
    c.extend([
        LocalGet(1),
        Call(virtual_call(
            Builtin::Compiler(FileManagerLocation),
            "isOutputLocation",
            "()Z",
            l,
        )?),
        If(EMPTY),
        LocalGet(ARG),
        LocalSet(ITEM),
    ]);
    // Unlike setLocation, -d/-s/-h may designate a directory yet to be created.
    append_path(&list, l, c)?;
    let array = l.classes.load("[Ljava/lang/String;")?;
    let separator = char::from_u32(PATH_SEPARATOR.into()).unwrap().to_string();
    c.extend([
        Else,
        LocalGet(ARG),
        Call(concat::word(&separator, l)),
        I32Const(-1),
        Call(virtual_call(
            Builtin::String,
            "split",
            "(Ljava/lang/String;I)[Ljava/lang/String;",
            l,
        )?),
        LocalSet(ARG),
        Block(EMPTY),
        Loop(EMPTY),
        LocalGet(INDEX),
        LocalGet(ARG),
        RefCastNonNull(HeapType::Concrete(array)),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(ARG),
        RefCastNonNull(HeapType::Concrete(array)),
        LocalGet(INDEX),
        ArrayGet(array),
        LocalSet(ITEM),
        LocalGet(INDEX),
        I32Const(1),
        I32Add,
        LocalSet(INDEX),
        LocalGet(ITEM),
        Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        If(EMPTY),
        LocalGet(1),
        GlobalGet(l.object_constant(standard, "CLASS_PATH").index),
        RefEq,
        I32Eqz,
        BrIf(1),
        Call(concat::word(".", l)),
        LocalSet(ITEM),
        End,
    ]);
    append_path(&list, l, c)?;
    c.extend([Br(0), End, End, End, End]);
    if l.classes.target_release() >= 9 {
        c.extend([
            LocalGet(1),
            GlobalGet(l.object_constant(standard, "MODULE_SOURCE_PATH").index),
            RefEq,
            If(EMPTY),
        ]);
        configure_sources(l, c)?;
        c.push(End);
    }
    store_location(RESULT, l, c)?;
    c.push(I32Const(1));
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}

fn append_path<R: Read + Seek>(
    list: &ListBuilder,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    factory_path(ITEM, FACTORY_TMP, l, c)?;
    c.extend([
        Call(virtual_call(PATH, "toString", STR, l)?),
        LocalSet(ITEM),
        LocalGet(PREFIX),
        RefIsNull,
        I32Eqz,
        If(EMPTY),
        LocalGet(PREFIX),
        LocalGet(ITEM),
        Call(l.concatenate_strings(2)),
        LocalSet(ITEM),
        End,
        LocalGet(RESULT),
        LocalGet(ITEM),
        Call(virtual_call(LIST, "contains", "(Ljava/lang/Object;)Z", l)?),
        I32Eqz,
        If(EMPTY),
    ]);
    list.append(RESULT, ITEM, c);
    c.push(End);
    Ok(())
}

// Keep patch roots as "module=path" in the private location list. This
// preserves '=' and path separators introduced by a custom PathFactory.
// Build a fresh list so a failed option leaves earlier patches untouched.
fn prepare_patch<R: Read + Seek>(
    list: &ListBuilder,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let matches = virtual_call(Builtin::String, "matches", "(Ljava/lang/String;)Z", l)?;
    let substring = virtual_call(Builtin::String, "substring", "(I)Ljava/lang/String;", l)?;
    c.extend([
        LocalGet(ARG),
        Call(concat::word("[^/=]+=,*[^,].*", l)),
        Call(matches),
        I32Eqz,
        If(EMPTY),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([
        End,
        LocalGet(ARG),
        I32Const('=' as i32),
        Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
        I32Const(1),
        I32Add,
        LocalSet(INDEX),
        LocalGet(ARG),
        I32Const(0),
        LocalGet(INDEX),
        Call(virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            l,
        )?),
        LocalSet(PREFIX),
        LocalGet(ARG),
        LocalGet(INDEX),
        Call(substring),
        LocalSet(ARG),
        I32Const(0),
        LocalSet(INDEX),
    ]);
    get_paths(0, LocalGet(1), l, c)?;
    c.push(LocalSet(ITEM));
    let iteration = Iteration::new(l)?;
    iteration.begin(ITEM, FACTORY_TMP, c);
    c.extend([
        LocalTee(ITEM),
        LocalGet(PREFIX),
        Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        If(EMPTY),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(End);
    list.append(RESULT, ITEM, c);
    iteration.finish(c);
    // Preserve the module even when all search path elements are empty.
    list.append(RESULT, PREFIX, c);
    Ok(())
}

fn configure_sources<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let manager = l.classes.load_builtin(MANAGER);
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let string = l.runtime_string();
    let chars = l.classes.load("[C")?;
    let module = l.builtin_instance(Builtin::Compiler(ModuleFileLocation));
    field(manager, MODULES, 0, c);
    c.push(RefAsNonNull);
    c.extend(standard::text(2, string, chars));
    c.extend([
        LocalGet(RESULT),
        Call(virtual_call(LIST, "toArray", "()[Ljava/lang/Object;", l)?),
        RefCastNonNull(HeapType::Concrete(array)),
        I32Const(i32::from(l.classes.target_release())),
        I32Const(0),
        ArrayNewDefault(array),
        StructNewDefault(string),
        StructNewDefault(module),
        Call(l.import(Import::ConfigureJavaModuleSources)),
        LocalSet(ITEM),
        If(EMPTY),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([
        End,
        LocalGet(ITEM),
        RefIsNull,
        If(EMPTY),
        LocalGet(RESULT),
        Call(virtual_call(LIST, "clear", "()V", l)?),
        Else,
        LocalGet(ITEM),
        Call(static_call(
            Builtin::Streams(streams::Class::Arrays),
            "asList",
            "([Ljava/lang/Object;)Ljava/util/List;",
            l,
        )?),
        LocalSet(RESULT),
        End,
    ]);
    put_location(RESULT, l, c)?;
    c.extend([I32Const(1), Return]);
    Ok(())
}

//! Delegate javax.tools wrappers through the original Java interfaces.
use super::*;
use crate::java::classfile::VARARGS;
use crate::wasm::bytecode::{
    documents::{cast, nonnull, throw},
    reflection::Type,
};
use W::*;
const E: BlockType = BlockType::Empty;
pub(super) const JAVA: &str = "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;Ljavax/tools/JavaFileObject$Kind;[Ljavax/tools/FileObject;)Ljavax/tools/JavaFileObject;";
pub(super) const RESOURCE: &str = "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;Ljava/lang/String;[Ljavax/tools/FileObject;)Ljavax/tools/FileObject;";
pub(super) const SERVICE: &str =
    "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/Class;)Ljava/util/ServiceLoader;";
pub(super) const CONTAINS: &str =
    "(Ljavax/tools/JavaFileManager$Location;Ljavax/tools/FileObject;)Z";
const OUTPUT: &str = "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;Ljava/lang/String;Ljavax/tools/FileObject;)Ljavax/tools/FileObject;";
const OPTION: (&str, &str) = ("isSupportedOption", "(Ljava/lang/String;)I");

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Delegate(Class, &'static str, &'static str),
    Origin(bool),
    Unsupported,
    Contains,
}

fn target(class: Class) -> Option<(Class, &'static str)> {
    Some(match class {
        ForwardingFileObject => (FileObject, "(Ljavax/tools/FileObject;)V"),
        ForwardingJavaFileObject => (JavaFileObject, "(Ljavax/tools/JavaFileObject;)V"),
        ForwardingJavaFileManager => (JavaFileManager, "(Ljavax/tools/JavaFileManager;)V"),
        _ => return None,
    })
}

pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
    target(class).into_iter().flat_map(move |(owner, init)| {
        std::iter::once(("<init>", init))
            .chain(super::Method::operation_signatures(owner))
            .chain((class == ForwardingJavaFileManager).then_some(OPTION))
    })
}

pub(super) fn find(class: Class, name: &str, desc: &str) -> Option<Method> {
    let (owner, _) = target(class)?;
    let (n, d) = signatures(class).find(|&(n, d)| n == name && d == desc)?;
    Some(if n == "<init>" {
        Method::Init
    } else {
        Method::Delegate(
            if (n, d) == OPTION {
                OptionChecker
            } else {
                owner
            },
            n,
            d,
        )
    })
}

impl Method {
    pub(super) fn since(self) -> u16 {
        match self {
            Self::Origin(_) => 18,
            Self::Contains | Self::Unsupported => 9,
            Self::Delegate(owner, n, d) => super::Method::operation(owner, n, d).unwrap().since(),
            Self::Init => 8,
        }
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init => PROTECTED,
            Self::Origin(_) | Self::Delegate(_, _, JAVA | RESOURCE) => PUBLIC | VARARGS,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: Class,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let base = if class == ForwardingJavaFileObject {
            ForwardingFileObject
        } else {
            class
        };
        let ty = l.builtin_instance(Builtin::Compiler(base));
        match self {
            Self::Init => {
                nonnull(1, l, c);
                c.extend([
                    LocalGet(0),
                    cast(ty),
                    LocalGet(1),
                    StructSet {
                        struct_type_index: ty,
                        field_index: 0,
                    },
                ]);
            }
            Self::Unsupported => throw(Builtin::UnsupportedOperationException, l, c),
            Self::Contains => {
                nonnull(1, l, c);
                nonnull(2, l, c);
                // Only the standard manager's own files have a backing path.
                // In particular a forwarding file is not itself a path file.
                for file in [PathFileObject, ArchiveFileObject] {
                    let index = l.classes.load_builtin(Builtin::Compiler(file));
                    c.extend([
                        LocalGet(2),
                        RefTestNonNull(wasm_encoder::HeapType::Concrete(index)),
                    ]);
                }
                c.extend([I32Or, I32Eqz, If(E)]);
                throw(Builtin::IllegalArgumentException, l, c);
                c.push(End);
                // inferBinaryName rejects module-oriented locations. For those
                // locations resolve the containing module by file instead.
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(
                        Builtin::Compiler(FileManagerLocation),
                        "isModuleOrientedLocation",
                        "()Z",
                        l,
                    )?),
                    If(BlockType::Result(PAYLOAD)),
                    LocalGet(0),
                    LocalGet(1),
                    LocalGet(2),
                    Call(virtual_call(
                        Builtin::Compiler(JavaFileManager),
                        "getLocationForModule",
                        "(Ljavax/tools/JavaFileManager$Location;Ljavax/tools/JavaFileObject;)Ljavax/tools/JavaFileManager$Location;",
                        l,
                    )?),
                    Else,
                    LocalGet(0),
                    LocalGet(1),
                    LocalGet(2),
                    Call(virtual_call(
                        Builtin::Compiler(JavaFileManager),
                        "inferBinaryName",
                        "(Ljavax/tools/JavaFileManager$Location;Ljavax/tools/JavaFileObject;)Ljava/lang/String;",
                        l,
                    )?),
                    End,
                    RefIsNull,
                    I32Eqz,
                ]);
            }
            Self::Origin(java) => origin(java, l, c)?,
            Self::Delegate(owner, n, d) => {
                if matches!(d, JAVA | RESOURCE) {
                    // Preserve an override of the older single-sibling API.
                    let java = d == JAVA;
                    let classes = l.classes.load("[Ljava/lang/Class;")?;
                    c.extend([
                        LocalGet(0),
                        Call(l.object_class_function()),
                        Call(concat::word(output(java).0, l)),
                    ]);
                    for arg in [
                        Builtin::Compiler(FileManagerLocation),
                        Builtin::String,
                        if java {
                            Builtin::Compiler(JavaFileKind)
                        } else {
                            Builtin::String
                        },
                        Builtin::Compiler(FileObject),
                    ] {
                        let t = l.classes.load_builtin(arg);
                        c.push(Call(Type::Reference(t).mirror(l)));
                    }
                    c.extend([
                        ArrayNewFixed {
                            array_type_index: classes,
                            array_size: 4,
                        },
                        Call(virtual_call(
                            Builtin::Class,
                            "getMethod",
                            "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
                            l,
                        )?),
                        Call(virtual_call(
                            Builtin::Method,
                            "getDeclaringClass",
                            "()Ljava/lang/Class;",
                            l,
                        )?),
                        Call(Type::Reference(ty).mirror(l)),
                        RefEq,
                        I32Eqz,
                        If(E),
                    ]);
                    origin(java, l, c)?;
                    c.extend([Return, End]);
                }
                field(ty, 0, 0, c);
                let mut params = &d[1..d.find(')').unwrap()];
                let mut idx = 1;
                while !params.is_empty() {
                    Type::parse(&mut params, l)?;
                    c.push(LocalGet(idx));
                    idx += 1;
                }
                c.push(Call(virtual_call(Builtin::Compiler(owner), n, d, l)?));
            }
        }
        Ok(vec![])
    }
}
fn output(java: bool) -> (&'static str, &'static str) {
    if java {
        ("getJavaFileForOutput", FILE_FOR_OUTPUT)
    } else {
        ("getFileForOutput", OUTPUT)
    }
}

fn origin<R: Read + Seek>(java: bool, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let (name, desc) = output(java);
    let array = l.classes.load("[Ljavax/tools/FileObject;")?;
    c.extend((0..4).map(LocalGet));
    c.extend([
        LocalGet(4),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        RefNull(NULL_REF),
        Else,
        LocalGet(4),
        cast(array),
        ArrayLen,
        If(BlockType::Result(PAYLOAD)),
        LocalGet(4),
        cast(array),
        I32Const(0),
        ArrayGet(array),
        Else,
        RefNull(NULL_REF),
        End,
        End,
        Call(virtual_call(
            Builtin::Compiler(JavaFileManager),
            name,
            desc,
            l,
        )?),
    ]);
    Ok(())
}

// Task input resolution needs the standard manager's search paths, while
// output callbacks must continue to go through the outermost decorator.
pub(super) fn unwrap_manager<R: Read + Seek>(
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let ty = l
        .classes
        .load_builtin(Builtin::Compiler(ForwardingJavaFileManager));
    c.extend([
        Block(E),
        Loop(E),
        LocalGet(local),
        RefTestNonNull(wasm_encoder::HeapType::Concrete(ty)),
        I32Eqz,
        BrIf(1),
    ]);
    field(ty, 0, local, c);
    c.extend([LocalSet(local), Br(0), End, End]);
}

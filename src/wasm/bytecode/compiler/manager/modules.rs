//! Module-specific locations exposed by the standard Java file manager.

use anyhow::Context;

use crate::wasm::archive_runtime::compiler_modules as abi;

use super::*;

pub(in crate::wasm::bytecode::compiler) const MODULE_FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32];
const DISPLAY: u32 = 0;
const NAME: u32 = 1;
pub(super) const PATHS_FIELD: u32 = 2;
const OUTPUT: u32 = 3;
const MODULE: Builtin = Builtin::Compiler(ModuleFileLocation);
const LOCATION_INTERFACE: Builtin = Builtin::Compiler(FileManagerLocation);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    ByName,
    ByFile,
    List,
    Infer,
    Set,
    Name,
    Output,
}

impl Method {
    pub fn emit<R: Read + Seek>(
        self,
        class: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(class, JavaFileManager | StandardJavaFileManager) {
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::UnsupportedOperationException),
            ));
            return Ok(vec![]);
        }
        match self {
            Self::Name | Self::Output => {
                let module = linker.classes.load_builtin(MODULE);
                field(
                    module,
                    if matches!(self, Self::Name) {
                        DISPLAY
                    } else {
                        OUTPUT
                    },
                    0,
                    code,
                );
                Ok(vec![])
            }
            Self::Infer => infer(linker, code),
            _ => resolve(self, linker, code),
        }
    }
}

pub(super) fn reset<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if linker.classes.target_release() < 11 {
        return Ok(());
    }
    let manager = linker.classes.load_builtin(MANAGER);
    let standard = linker
        .classes
        .load_builtin(Builtin::Compiler(StandardLocation));
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(standard)),
        W::If(BlockType::Empty),
    ]);
    field(manager, MODULES, 0, code);
    code.extend([W::RefAsNonNull, W::LocalGet(1)]);
    // The standard Location name is the module-table key.
    code.push(W::Call(virtual_call(
        LOCATION_INTERFACE,
        "getName",
        STR,
        linker,
    )?));
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend(standard::backing(string, chars));
    code.extend([
        W::Call(linker.import(Import::ResetJavaCompilerModules)),
        W::End,
    ]);
    Ok(())
}

/// Emits the built-in system module name or null for other locations.
pub(super) fn system_name<R: Read + Seek>(
    location: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if linker.classes.target_release() < 11 {
        code.push(W::RefNull(NULL_REF));
        return;
    }
    let module = linker.classes.load_builtin(MODULE);
    code.extend([
        W::LocalGet(location),
        W::RefTestNonNull(HeapType::Concrete(module)),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(module, PATHS_FIELD, location, code);
    code.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
    field(module, NAME, location, code);
    code.extend([
        W::Else,
        W::RefNull(NULL_REF),
        W::End,
        W::Else,
        W::RefNull(NULL_REF),
        W::End,
    ]);
}

fn infer<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    let module = linker.classes.load_builtin(MODULE);
    let oriented = virtual_call(
        LOCATION_INTERFACE,
        "isModuleOrientedLocation",
        "()Z",
        linker,
    )?;
    code.extend([W::LocalGet(1), W::Call(oriented), W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(concat::word("expected a package-oriented location", linker)),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(module)),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(module, NAME, 1, code);
    code.extend([W::Else, W::RefNull(NULL_REF), W::End]);
    Ok(vec![])
}

struct Resolve {
    string: u32,
    chars: u32,
    storage: u32,
    array: u32,
}

impl Resolve {
    const ROOTS: u32 = 4;
    const INPUT: u32 = 5;
    const OPER: u32 = 6;
    const PATHS: u32 = 7;
    const MESSAGE: u32 = 8;
    const STATUS: u32 = 9;
    const REPLY: u32 = 10;
    const INDEX: u32 = 11;
    const LIST: u32 = 12;
    const ITEM: u32 = 13;
    const ITEMS: u32 = 14;

    fn locals(method: Method) -> Vec<ValType> {
        let mut locals = vec![
            PAYLOAD;
            match method {
                Method::List => 2,
                Method::ByName | Method::ByFile => 1,
                _ => 0,
            }
        ];
        locals.extend([
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            PAYLOAD,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
        ]);
        locals
    }

    fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        let array = linker.classes.load("[Ljava/lang/Object;")?;
        Ok(Self {
            string: linker.runtime_string(),
            chars: linker.classes.load("[C")?,
            storage: linker
                .classes
                .reference_array()
                .context("compiler module location lists")?,
            array,
        })
    }

    fn input<R: Read + Seek>(
        &self,
        method: Method,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        match method {
            Method::ByFile => {
                nonnull(2, linker, code);
                let archive = linker.classes.load_builtin(input::ARCHIVE);
                let path_file = linker.classes.load_builtin(PATH_FILE);
                code.extend([
                    W::LocalGet(2),
                    W::RefTestNonNull(HeapType::Concrete(archive)),
                    W::If(BlockType::Empty),
                ]);
                field(archive, input::ARCHIVE_PATH, 2, code);
                code.push(W::LocalSet(Self::INPUT));
                input::system_member(archive, 2, linker, code)?;
                code.extend([
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(abi::FIND_SYSTEM_FILE),
                    W::Else,
                    W::I32Const(abi::FIND_ARCHIVE),
                    W::End,
                    W::LocalSet(Self::OPER),
                    W::Else,
                    W::LocalGet(2),
                    W::RefTestNonNull(HeapType::Concrete(path_file)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                ]);
                field(path_file, FILE_PATH, 2, code);
                code.extend([
                    W::Call(virtual_call(PATH, "toString", STR, linker)?),
                    W::LocalSet(Self::INPUT),
                    W::I32Const(abi::FIND_FILE),
                    W::LocalSet(Self::OPER),
                    W::End,
                ]);
            }
            Method::ByName | Method::Set => {
                nonnull(2, linker, code);
                let operation = if matches!(method, Method::Set) {
                    abi::SET
                } else {
                    abi::FIND_NAME
                };
                code.extend([
                    W::LocalGet(2),
                    W::LocalSet(Self::INPUT),
                    W::I32Const(operation),
                    W::LocalSet(Self::OPER),
                ]);
            }
            Method::List => code.extend([W::I32Const(abi::LIST), W::LocalSet(Self::OPER)]),
            _ => unreachable!(),
        }
        if matches!(method, Method::Set) {
            self.set_paths(linker, code)?;
        }
        Ok(())
    }

    fn set_paths<R: Read + Seek>(
        &self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        nonnull(3, linker, code);
        let paths = ListBuilder::new(linker)?;
        let iterator = Iteration::new(linker)?;
        let path_class = linker.classes.load_builtin(PATH);
        paths.allocate(Self::PATHS, code);
        iterator.begin(3, Self::ITEMS, code);
        linker.checked_cast(path_class, Self::ITEM, code);
        code.push(W::LocalSet(Self::ITEM));
        nonnull(Self::ITEM, linker, code);
        code.extend([
            W::LocalGet(Self::ITEM),
            W::Call(virtual_call(PATH, "toString", STR, linker)?),
            W::LocalSet(Self::ITEM),
        ]);
        paths.append(Self::PATHS, Self::ITEM, code);
        iterator.finish(code);
        paths.store_array(Self::PATHS, Self::PATHS, code);
        Ok(())
    }

    fn query<R: Read + Seek>(
        &self,
        method: Method,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        nonnull(1, linker, code);
        let oriented = virtual_call(
            LOCATION_INTERFACE,
            "isModuleOrientedLocation",
            "()Z",
            linker,
        )?;
        let output = virtual_call(LOCATION_INTERFACE, "isOutputLocation", "()Z", linker)?;
        let name = virtual_call(LOCATION_INTERFACE, "getName", STR, linker)?;
        code.extend([
            W::LocalGet(1),
            W::Call(oriented),
            W::LocalGet(1),
            W::Call(output),
            W::I32Or,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::Call(concat::word(
                "expected a module-oriented or output location",
                linker,
            )),
            code,
        );
        code.push(W::End);
        if matches!(method, Method::Set) {
            reject_patch_parent(linker, code);
        }
        self.input(method, linker, code)?;
        get_paths(0, W::LocalGet(1), linker, code)?;
        code.push(W::LocalSet(Self::ROOTS));
        if matches!(method, Method::ByName) {
            self.source_output(linker, code)?;
        }

        let manager = linker.classes.load_builtin(MANAGER);
        field(manager, MODULES, 0, code);
        code.extend([W::RefAsNonNull, W::LocalGet(1), W::Call(name)]);
        code.extend(standard::backing(self.string, self.chars));
        code.extend([
            W::LocalGet(1),
            W::Call(output),
            W::I32Eqz,
            W::LocalGet(Self::ROOTS),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
            W::LocalGet(Self::ROOTS),
            W::Call(virtual_call(
                Builtin::Collections(collections::Class::Collection),
                "toArray",
                "()[Ljava/lang/Object;",
                linker,
            )?),
            W::End,
            W::RefCastNullable(HeapType::Concrete(self.storage)),
            W::LocalGet(Self::OPER),
            W::LocalGet(Self::INPUT),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
        ]);
        code.extend(standard::text(Self::INPUT, self.string, self.chars));
        let module = linker.builtin_instance(MODULE);
        code.extend([
            W::End,
            W::RefCastNullable(HeapType::Concrete(self.chars)),
            W::LocalGet(Self::PATHS),
            W::RefCastNullable(HeapType::Concrete(self.storage)),
            W::I32Const(i32::from(linker.classes.target_release())),
            W::I32Const(0),
            W::ArrayNewDefault(self.array),
            W::StructNewDefault(self.string),
            W::StructNewDefault(module),
            W::Call(linker.import(Import::ResolveJavaCompilerModules)),
            W::LocalSet(Self::REPLY),
            W::LocalSet(Self::MESSAGE),
            W::LocalTee(Self::STATUS),
            W::If(BlockType::Empty),
            W::LocalGet(Self::MESSAGE),
            W::RefCastNonNull(HeapType::Concrete(self.chars)),
            W::StructNew(self.string),
            W::LocalSet(Self::MESSAGE),
            W::LocalGet(Self::STATUS),
            W::I32Const(abi::BAD_PATH),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(Self::MESSAGE),
            code,
        );
        code.push(W::End);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IOException),
            W::LocalGet(Self::MESSAGE),
            code,
        );
        code.push(W::End);
        Ok(())
    }

    fn source_output<R: Read + Seek>(
        &self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let standard = Builtin::Compiler(StandardLocation);
        let class = linker.classes.load_builtin(standard);
        code.push(W::Call(linker.initialize(class)));
        let source = linker.object_constant(standard, "SOURCE_OUTPUT").index;
        let output = linker.object_constant(standard, "CLASS_OUTPUT").index;
        code.extend([
            W::LocalGet(Self::ROOTS),
            W::RefIsNull,
            W::LocalGet(1),
            W::GlobalGet(source),
            W::RefEq,
            W::I32And,
            W::If(BlockType::Empty),
            W::GlobalGet(output),
            W::LocalSet(1),
        ]);
        get_paths(0, W::LocalGet(1), linker, code)?;
        code.extend([W::LocalSet(Self::ROOTS), W::End]);
        Ok(())
    }

    fn list<R: Read + Seek>(
        &self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let list = ListBuilder::new(linker)?;
        let set_type = Builtin::Collections(collections::Class::LinkedHashSet);
        let class = linker.builtin_instance(set_type);
        let init = file_objects::constructor(set_type, "()V", OBJECT, linker)?;
        let add = virtual_call(set_type, "add", "(Ljava/lang/Object;)Z", linker)?;
        list.allocate(Self::LIST, code);
        code.extend([
            W::Block(BlockType::Empty),
            W::LocalGet(Self::REPLY),
            W::RefIsNull,
            W::BrIf(0),
            W::StructNewDefault(class),
            W::LocalTee(Self::ITEMS),
            W::Call(init),
            W::Loop(BlockType::Empty),
            W::LocalGet(Self::INDEX),
            W::LocalGet(Self::REPLY),
            W::RefCastNonNull(HeapType::Concrete(self.storage)),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(Self::REPLY),
            W::RefCastNonNull(HeapType::Concrete(self.storage)),
            W::LocalGet(Self::INDEX),
            W::ArrayGet(self.storage),
            W::LocalTee(Self::ITEM),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        list.append(Self::LIST, Self::ITEMS, code);
        code.extend([
            W::StructNewDefault(class),
            W::LocalTee(Self::ITEMS),
            W::Call(init),
            W::Else,
            W::LocalGet(Self::ITEMS),
            W::LocalGet(Self::ITEM),
            W::Call(add),
            W::Drop,
            W::End,
            W::LocalGet(Self::INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(Self::INDEX),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(Self::LIST),
        ]);
        Ok(())
    }
}

fn resolve<R: Read + Seek>(
    method: Method,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let resolve = Resolve::new(linker)?;
    resolve.query(method, linker, code)?;
    match method {
        Method::List => resolve.list(linker, code)?,
        Method::ByFile | Method::ByName => code.extend([
            W::LocalGet(Resolve::REPLY),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
            W::LocalGet(Resolve::REPLY),
            W::RefCastNonNull(HeapType::Concrete(resolve.storage)),
            W::I32Const(0),
            W::ArrayGet(resolve.storage),
            W::End,
        ]),
        Method::Set => {}
        _ => unreachable!(),
    }
    Ok(Resolve::locals(method))
}

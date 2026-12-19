//! ClassFile options, factory methods for Superclass/Interfaces,
//! ClassEntry/Utf8Entry helpers, AttributeMapper.stability, and ClassHierarchyResolver.
use super::*;
use crate::wasm::bytecode::{
    documents::throw,
    memberentry, opcodes,
};
use W::*;
use crate::wasm::bytecode::Code;

const OPTION_ARRAY: &str = "[Ljava/lang/classfile/ClassFile$Option;";
const INFO: &str = "Ljava/lang/classfile/ClassHierarchyResolver$ClassHierarchyInfo;";
const CLASS_DESC: &str = "Ljava/lang/constant/ClassDesc;";
const MAP: Builtin = Builtin::Collections(Collection::Map);
const COLLECTION: Builtin = Builtin::Collections(Collection::Collection);

fn by_name(name: &str) -> Builtin {
    Builtin::by_name(name).expect("classfile dependency builtin")
}

#[derive(Clone, Copy)]
pub(crate) enum Op {
    OfOptions,
    WithOptions,
    ParsePath,
    AttrMapperOptionOf,
    HierarchyOptionOf,
    Stability,
    SuperclassOf,
    InterfacesOf(bool, bool),
    ClassConstantValue,
    ClassMatches,
    Utf8IsFieldType,
    Utf8IsMethodType,
    ModelConstantPool,
    InfoOfClass,
    InfoOfInterface,
    ResolverDefault,
    ResolverOrElse,
    ResolverCached(bool),
    ResolverOfMap,
    ResolverOfClassLoading(bool),
    ResolverOfResourceParsing(bool),
    ResolverGetInfo,
}

impl Op {
    pub(super) fn access(self) -> u16 {
        use crate::java::classfile::VARARGS;
        match self {
            Self::OfOptions | Self::InterfacesOf(_, true) => STATIC | VARARGS,
            Self::AttrMapperOptionOf
            | Self::HierarchyOptionOf
            | Self::SuperclassOf
            | Self::InterfacesOf(_, false)
            | Self::InfoOfClass
            | Self::InfoOfInterface
            | Self::ResolverDefault
            | Self::ResolverOfMap
            | Self::ResolverOfClassLoading(_)
            | Self::ResolverOfResourceParsing(_) => STATIC,
            Self::WithOptions => VARARGS,
            _ => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::OfOptions => {
                // static ClassFile.of(Option... options): validate array & elements non-null
                let arr = l.classes.load(OPTION_ARRAY)?;
                nonnull(0, l, c);
                validate_options_array(0, arr, 1, 2, c, l);
                c.extend([
                    LocalGet(0),
                    StructNew(l.builtin_instance(Context.builtin())),
                ]);
                Ok(vec![ValType::I32, ValType::I32])
            }
            Self::WithOptions => {
                // Context.withOptions(Option... options): validate array & elements non-null
                let arr = l.classes.load(OPTION_ARRAY)?;
                nonnull(1, l, c);
                validate_options_array(1, arr, 2, 3, c, l);
                c.extend([
                    LocalGet(1),
                    StructNew(l.builtin_instance(Context.builtin())),
                ]);
                Ok(vec![ValType::I32, ValType::I32])
            }
            Self::ParsePath => {
                // default ClassFile.parse(Path path): parse(Files.readAllBytes(path))
                nonnull(1, l, c);
                let files = by_name("java/nio/file/Files");
                c.extend([
                    LocalGet(0),
                    LocalGet(1),
                    Call(static_call(
                        class,
                        files,
                        "readAllBytes",
                        "(Ljava/nio/file/Path;)[B",
                        l,
                    )?),
                    Call(virtual_call(File.builtin(), "parse", PARSE, l)?),
                ]);
                Ok(vec![])
            }
            Self::AttrMapperOptionOf => {
                nonnull(0, l, c);
                c.extend([
                    LocalGet(0),
                    StructNew(l.builtin_instance(ParsedAttributeMapperOption.builtin())),
                ]);
                Ok(vec![])
            }
            Self::HierarchyOptionOf => {
                nonnull(0, l, c);
                c.extend([
                    LocalGet(0),
                    StructNew(l.builtin_instance(ParsedClassHierarchyResolverOption.builtin())),
                ]);
                Ok(vec![])
            }
            Self::Stability => {
                // StandardMapper.stability() -> AttributeMapper$AttributeStability
                let stability = Builtin::Opcodes(opcodes::Class::AttributeStability);
                let ty = l.builtin_instance(stability);
                c.push(Call(l.initialize(ty)));
                field(class, 2, 0, c);
                c.push(LocalSet(1));
                let names = ["STATELESS", "CP_REFS", "LABELS", "UNSTABLE", "UNKNOWN"];
                for (i, name) in names.iter().enumerate() {
                    if i + 1 < names.len() {
                        c.extend([
                            LocalGet(1),
                            I32Const(i as i32),
                            I32Eq,
                            If(BlockType::Empty),
                            GlobalGet(l.object_constant(stability, name).index),
                            Return,
                            End,
                        ]);
                    } else {
                        c.push(GlobalGet(l.object_constant(stability, name).index));
                    }
                }
                Ok(vec![ValType::I32])
            }
            Self::SuperclassOf => {
                nonnull(0, l, c);
                c.extend([
                    LocalGet(0),
                    StructNew(l.builtin_instance(ParsedSuperclass.builtin())),
                ]);
                Ok(vec![])
            }
            Self::InterfacesOf(symbols, array) => {
                nonnull(0, l, c);
                attributes::class_list(None, symbols, array, class, l, c)?;
                c.push(StructNew(l.builtin_instance(ParsedInterfaces.builtin())));
                Ok(attributes::list_locals())
            }
            Self::ClassConstantValue => {
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(
                        ClassEntry.builtin(),
                        "asSymbol",
                        "()Ljava/lang/constant/ClassDesc;",
                        l,
                    )?),
                ]);
                Ok(vec![])
            }
            Self::ClassMatches => {
                nonnull(1, l, c);
                c.extend([
                    LocalGet(0),
                    Call(virtual_call(
                        ClassEntry.builtin(),
                        "asSymbol",
                        "()Ljava/lang/constant/ClassDesc;",
                        l,
                    )?),
                    LocalGet(1),
                    Call(virtual_call(
                        ClassDesc.builtin(),
                        "equals",
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                ]);
                Ok(vec![])
            }
            Self::Utf8IsFieldType => {
                nonnull(1, l, c);
                field(class, 0, 0, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(
                        ClassDesc.builtin(),
                        "descriptorString",
                        TEXT,
                        l,
                    )?),
                    Call(virtual_call(
                        Builtin::String,
                        "equals",
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                ]);
                Ok(vec![])
            }
            Self::Utf8IsMethodType => {
                nonnull(1, l, c);
                field(class, 0, 0, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(
                        MethodTypeDesc.builtin(),
                        "descriptorString",
                        TEXT,
                        l,
                    )?),
                    Call(virtual_call(
                        Builtin::String,
                        "equals",
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                ]);
                Ok(vec![])
            }
            Self::ModelConstantPool => {
                // ParsedClass.constantPool(): lazily cache a ConstantPool instance in slot 7
                cached(class, 7, c, |c| {
                    let builder = Builtin::MemberEntry(memberentry::Class::ConstantPoolBuilder);
                    c.push(Call(static_call(
                        class,
                        builder,
                        "of",
                        "()Ljava/lang/classfile/constantpool/ConstantPoolBuilder;",
                        l,
                    )?));
                    Ok(())
                })?;
                Ok(vec![PAYLOAD])
            }
            Self::InfoOfClass => {
                // ClassHierarchyInfo.ofClass(ClassDesc superClass) -> kind=0, super=arg0
                c.extend([
                    I32Const(0),
                    LocalGet(0),
                    StructNew(l.builtin_instance(HierarchyInfo.builtin())),
                ]);
                Ok(vec![])
            }
            Self::InfoOfInterface => {
                // ClassHierarchyInfo.ofInterface() -> kind=1, super=null
                let info = l.builtin_instance(HierarchyInfo.builtin());
                let cache = l.global(Value::Ref(info));
                c.extend([
                    GlobalGet(cache),
                    RefIsNull,
                    If(BlockType::Empty),
                    I32Const(1),
                    RefNull(NULL_REF),
                    StructNew(info),
                    GlobalSet(cache),
                    End,
                    GlobalGet(cache),
                ]);
                Ok(vec![])
            }
            Self::ResolverDefault => {
                // ClassHierarchyResolver.defaultResolver() -> class loading via system class loader
                let loader_cls = Builtin::ClassLoader;
                c.extend([
                    Call(static_call(
                        class,
                        loader_cls,
                        "getSystemClassLoader",
                        "()Ljava/lang/ClassLoader;",
                        l,
                    )?),
                    Call(static_call(
                        class,
                        ClassHierarchyResolver.builtin(),
                        "ofClassLoading",
                        "(Ljava/lang/ClassLoader;)Ljava/lang/classfile/ClassHierarchyResolver;",
                        l,
                    )?),
                ]);
                Ok(vec![])
            }
            Self::ResolverOrElse => {
                // default ClassHierarchyResolver.orElse(ClassHierarchyResolver other)
                nonnull(1, l, c);
                // ResolverImpl(kind=0: orElse, a=this, b=other)
                c.extend([
                    I32Const(0),
                    LocalGet(0),
                    LocalGet(1),
                    StructNew(l.builtin_instance(HierarchyResolverImpl.builtin())),
                ]);
                Ok(vec![])
            }
            Self::ResolverCached(with_supplier) => {
                // cached() or cached(Supplier<Map>)
                if with_supplier {
                    nonnull(1, l, c);
                    c.extend([
                        I32Const(1),
                        LocalGet(0),
                        LocalGet(1),
                        Call(virtual_call(
                            by_name("java/util/function/Supplier"),
                            "get",
                            "()Ljava/lang/Object;",
                            l,
                        )?),
                        StructNew(l.builtin_instance(HierarchyResolverImpl.builtin())),
                    ]);
                } else {
                    let (hm, init) = collections::constructor(
                        class,
                        Builtin::Collections(Collection::HashMap),
                        "()V",
                        l,
                    )?;
                    c.extend([
                        I32Const(1),
                        LocalGet(0),
                        StructNewDefault(hm),
                        LocalTee(1),
                        Call(init),
                        LocalGet(1),
                        StructNew(l.builtin_instance(HierarchyResolverImpl.builtin())),
                    ]);
                    return Ok(vec![PAYLOAD]);
                }
                Ok(vec![])
            }
            Self::ResolverOfMap => {
                // of(Collection<ClassDesc> interfaces, Map<ClassDesc, ClassDesc> classToSuperClass)
                nonnull(0, l, c);
                nonnull(1, l, c);
                c.extend([
                    I32Const(2),
                    LocalGet(0),
                    LocalGet(1),
                    StructNew(l.builtin_instance(HierarchyResolverImpl.builtin())),
                ]);
                Ok(vec![])
            }
            Self::ResolverOfClassLoading(lookup) => {
                nonnull(0, l, c);
                c.extend([
                    I32Const(if lookup { 4 } else { 3 }),
                    LocalGet(0),
                    RefNull(NULL_REF),
                    StructNew(l.builtin_instance(HierarchyResolverImpl.builtin())),
                ]);
                Ok(vec![])
            }
            Self::ResolverOfResourceParsing(loader) => {
                nonnull(0, l, c);
                c.extend([
                    I32Const(if loader { 6 } else { 5 }),
                    LocalGet(0),
                    RefNull(NULL_REF),
                    StructNew(l.builtin_instance(HierarchyResolverImpl.builtin())),
                ]);
                Ok(vec![])
            }
            Self::ResolverGetInfo => emit_resolver_get_info(class, l, c),
        }
    }
}

fn validate_options_array<R: Read + Seek>(
    arr_local: u32,
    arr_ty: u32,
    idx: u32,
    len: u32,
    c: &mut Code,
    l: &mut Linker<R>,
) {
    c.extend([
        LocalGet(arr_local),
        cast(arr_ty),
        ArrayLen,
        LocalSet(len),
        I32Const(0),
        LocalSet(idx),
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
        LocalGet(idx),
        LocalGet(len),
        I32GeU,
        BrIf(1),
        LocalGet(arr_local),
        cast(arr_ty),
        LocalGet(idx),
        ArrayGet(arr_ty),
        RefIsNull,
        If(BlockType::Empty),
    ]);
    throw(Builtin::NullPointerException, l, c);
    c.extend([
        End,
        LocalGet(idx),
        I32Const(1),
        I32Add,
        LocalSet(idx),
        Br(0),
        End,
        End,
    ]);
}

/// Emit `HierarchyResolverImpl.getClassInfo(ClassDesc desc)`.
/// Fields: 0 = kind (i32), 1 = a (PAYLOAD), 2 = b (PAYLOAD).
/// kind 0: orElse (a=primary, b=fallback)
/// kind 1: cached (a=delegate, b=Map)
/// kind 2: of(interfaces, classToSuperClass)
/// kind 3: ofClassLoading(ClassLoader)
/// kind 4: ofClassLoading(MethodHandles$Lookup)
/// kind 5: ofResourceParsing(Function<ClassDesc, InputStream>)
/// kind 6: ofResourceParsing(ClassLoader)
fn emit_resolver_get_info<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    // locals: 0=this, 1=desc, 2=kind(i32), 3=tmp1(PAYLOAD), 4=tmp2(PAYLOAD)
    nonnull(1, l, c);
    field(class, 0, 0, c);
    c.push(LocalSet(2));

    let get_info = virtual_call(
        ClassHierarchyResolver.builtin(),
        "getClassInfo",
        &format!("({CLASS_DESC}){INFO}"),
        l,
    )?;

    // kind 0: orElse
    c.extend([LocalGet(2), I32Const(0), I32Eq, If(BlockType::Empty)]);
    field(class, 1, 0, c);
    c.extend([
        LocalGet(1),
        Call(get_info),
        LocalTee(3),
        RefIsNull,
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(3),
        Return,
        End,
    ]);
    field(class, 2, 0, c);
    c.extend([LocalGet(1), Call(get_info), Return, End]);

    // kind 1: cached
    c.extend([LocalGet(2), I32Const(1), I32Eq, If(BlockType::Empty)]);
    field(class, 2, 0, c);
    c.extend([
        LocalGet(1),
        Call(virtual_call(MAP, "containsKey", "(Ljava/lang/Object;)Z", l)?),
        If(BlockType::Empty),
    ]);
    field(class, 2, 0, c);
    c.extend([
        LocalGet(1),
        Call(virtual_call(MAP, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?),
        Return,
        End,
    ]);
    field(class, 1, 0, c);
    c.extend([LocalGet(1), Call(get_info), LocalSet(3)]);
    field(class, 2, 0, c);
    c.extend([
        LocalGet(1),
        LocalGet(3),
        Call(virtual_call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        Drop,
        LocalGet(3),
        Return,
        End,
    ]);

    // kind 2: of(interfaces, classToSuperClass)
    c.extend([LocalGet(2), I32Const(2), I32Eq, If(BlockType::Empty)]);
    field(class, 1, 0, c);
    c.extend([
        LocalGet(1),
        Call(virtual_call(COLLECTION, "contains", "(Ljava/lang/Object;)Z", l)?),
        If(BlockType::Empty),
        Call(static_call(
            class,
            ClassHierarchyInfo.builtin(),
            "ofInterface",
            &format!("(){INFO}"),
            l,
        )?),
        Return,
        End,
    ]);
    field(class, 2, 0, c);
    c.extend([
        LocalGet(1),
        Call(virtual_call(MAP, "containsKey", "(Ljava/lang/Object;)Z", l)?),
        If(BlockType::Empty),
    ]);
    field(class, 2, 0, c);
    c.extend([
        LocalGet(1),
        Call(virtual_call(MAP, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", l)?),
        Call(static_call(
            class,
            ClassHierarchyInfo.builtin(),
            "ofClass",
            &format!("({CLASS_DESC}){INFO}"),
            l,
        )?),
        Return,
        End,
        RefNull(NULL_REF),
        Return,
        End,
    ]);

    // kind 3/4/5/6: class loading / resource parsing fallback via Class.forName
    c.extend([
        LocalGet(1),
        Call(virtual_call(ClassDesc.builtin(), "isClassOrInterface", "()Z", l)?),
        I32Eqz,
        If(BlockType::Empty),
        RefNull(NULL_REF),
        Return,
        End,
    ]);
    // Convert descriptor "Lfoo/Bar;" -> "foo.Bar" via substring(1, len-1).replace('/', '.')
    c.extend([
        LocalGet(1),
        Call(virtual_call(ClassDesc.builtin(), "descriptorString", TEXT, l)?),
        LocalTee(3),
        I32Const(1),
        LocalGet(3),
        Call(virtual_call(Builtin::String, "length", "()I", l)?),
        I32Const(1),
        I32Sub,
        Call(virtual_call(Builtin::String, "substring", "(II)Ljava/lang/String;", l)?),
        I32Const('/' as i32),
        I32Const('.' as i32),
        Call(virtual_call(Builtin::String, "replace", "(CC)Ljava/lang/String;", l)?),
        LocalSet(3),
    ]);
    // For kind 5 (Function<ClassDesc, InputStream>): invoke function, parse if non-null
    c.extend([LocalGet(2), I32Const(5), I32Eq, If(BlockType::Empty)]);
    field(class, 1, 0, c);
    c.extend([
        LocalGet(1),
        Call(virtual_call(
            by_name("java/util/function/Function"),
            "apply",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        LocalTee(4),
        RefIsNull,
        If(BlockType::Empty),
        RefNull(NULL_REF),
        Return,
        End,
        Call(static_call(class, File.builtin(), "of", CONTEXT, l)?),
        LocalGet(4),
        Call(virtual_call(
            by_name("java/io/InputStream"),
            "readAllBytes",
            "()[B",
            l,
        )?),
        Call(virtual_call(File.builtin(), "parse", PARSE, l)?),
        LocalSet(4),
        LocalGet(4),
        Call(virtual_call(ClassModel.builtin(), "flags", FLAG, l)?),
        Call(virtual_call(AccessFlags.builtin(), "flagsMask", "()I", l)?),
        I32Const(i32::from(INTERFACE)),
        I32And,
        If(BlockType::Empty),
        Call(static_call(
            class,
            ClassHierarchyInfo.builtin(),
            "ofInterface",
            &format!("(){INFO}"),
            l,
        )?),
        Return,
        End,
        LocalGet(4),
        Call(virtual_call(ClassModel.builtin(), "superclass", OPTIONAL, l)?),
        LocalTee(4),
        Call(virtual_call(Builtin::Http(http::Class::Optional), "isPresent", "()Z", l)?),
        If(BlockType::Result(PAYLOAD)),
        LocalGet(4),
        Call(virtual_call(Builtin::Http(http::Class::Optional), "get", "()Ljava/lang/Object;", l)?),
        Call(virtual_call(ClassEntry.builtin(), "asSymbol", &format!("(){CLASS_DESC}"), l)?),
        Else,
        RefNull(NULL_REF),
        End,
        Call(static_call(
            class,
            ClassHierarchyInfo.builtin(),
            "ofClass",
            &format!("({CLASS_DESC}){INFO}"),
            l,
        )?),
        Return,
        End,
    ]);

    // Default / class loading (kinds 3, 4, 6): try Class.forName(binaryName)
    exceptions::open_catch(c);
    c.extend([
        LocalGet(3),
        Call(static_call(
            class,
            Builtin::Class,
            "forName",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            l,
        )?),
        LocalSet(4),
        LocalGet(4),
        Call(virtual_call(Builtin::Class, "isInterface", "()Z", l)?),
        If(BlockType::Empty),
        Call(static_call(
            class,
            ClassHierarchyInfo.builtin(),
            "ofInterface",
            &format!("(){INFO}"),
            l,
        )?),
        Return,
        End,
        LocalGet(4),
        Call(virtual_call(Builtin::Class, "getSuperclass", "()Ljava/lang/Class;", l)?),
        LocalTee(4),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        RefNull(NULL_REF),
        Else,
        LocalGet(4),
        Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
        Call(static_call(
            class,
            ClassDesc.builtin(),
            "of",
            &format!("(Ljava/lang/String;){CLASS_DESC}"),
            l,
        )?),
        End,
        Call(static_call(
            class,
            ClassHierarchyInfo.builtin(),
            "ofClass",
            &format!("({CLASS_DESC}){INFO}"),
            l,
        )?),
        Return,
    ]);
    exceptions::close_catch(c);
    // Exception caught -> drop exception and return null
    c.extend([Drop, RefNull(NULL_REF)]);
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

pub(super) fn stability_ordinal(kind: Kind) -> i32 {
    match kind {
        Kind::Deprecated
        | Kind::Synthetic
        | Kind::SourceDebugExtension
        | Kind::ModuleResolution => 0, // STATELESS
        Kind::CharacterRangeTable
        | Kind::LineNumberTable
        | Kind::LocalVariableTable
        | Kind::LocalVariableTypeTable
        | Kind::StackMapTable => 2, // LABELS
        Kind::RuntimeVisibleTypeAnnotations | Kind::RuntimeInvisibleTypeAnnotations => 3, // UNSTABLE
        Kind::Unknown => 4, // UNKNOWN
        _ => 1,             // CP_REFS
    }
}

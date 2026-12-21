//! Module attributes use two levels of counted tables. Preserve the outer
//! attribute and member cursors while writing directives and their targets.
use super::*;
const TARGETS: u32 = 25;
const J: u32 = 26;
const N: u32 = 27;
const MODULE: &str = "()Ljava/lang/classfile/constantpool/ModuleEntry;";
const PACKAGE: &str = "()Ljava/lang/classfile/constantpool/PackageEntry;";

fn table<R: Read + Seek>(
    nested: bool,
    owner: Builtin,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let (source, list, i, n) = if nested {
        (ROW, TARGETS, J, N)
    } else {
        (ITEM, RAW, CLASS_INDEX, CLASS_COUNT)
    };
    c.extend([
        LocalGet(source),
        call(owner, name, LIST, l)?,
        LocalTee(list),
        call(LIST_TYPE, "size", "()I", l)?,
        LocalSet(n),
    ]);
    check_count(n, l, c);
    c.extend([
        LocalGet(TAIL),
        LocalGet(n),
        call(Buffer.builtin(), "writeU2", "(I)V", l)?,
    ]);
    code::start(i, n, c);
    if nested {
        c.push(LocalGet(TAIL));
    }
    c.extend([
        LocalGet(list),
        LocalGet(i),
        call(LIST_TYPE, "get", "(I)Ljava/lang/Object;", l)?,
    ]);
    if nested {
        c.push(call(Buffer.builtin(), "writeIndex", INDEX, l)?);
        code::end(i, c);
    } else {
        c.push(LocalSet(ROW));
    }
    Ok(())
}

pub(super) fn write<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let w = Buffer.builtin();
    let size = call(w, "size", "()I", l)?;
    let u2 = call(w, "writeU2", "(I)V", l)?;
    for kind in [Kind::Module, Kind::ModuleResolution, Kind::ModuleHashes] {
        let a = AttributeType(kind).builtin();
        let ty = l.classes.load_builtin(a);
        c.push(LocalGet(ITEM));
        l.type_test(ty, c);
        c.extend([
            If(E),
            LocalGet(TAIL),
            size.clone(),
            LocalSet(LENGTH_OFFSET),
            LocalGet(TAIL),
            I32Const(0),
            call(w, "writeInt", "(I)V", l)?,
        ]);
        match kind {
            Kind::Module => {
                entry(ITEM, a, "moduleName", MODULE, l, c)?;
                c.extend([
                    LocalGet(TAIL),
                    LocalGet(ITEM),
                    call(a, "moduleFlagsMask", "()I", l)?,
                    u2.clone(),
                ]);
                entry(ITEM, a, "moduleVersion", OPTIONAL, l, c)?;
                for (name, info, key, desc, flags, targets) in [
                    (
                        "requires",
                        ModuleRequireInfo,
                        "requires",
                        MODULE,
                        "requiresFlagsMask",
                        "",
                    ),
                    (
                        "exports",
                        ModuleExportInfo,
                        "exportedPackage",
                        PACKAGE,
                        "exportsFlagsMask",
                        "exportsTo",
                    ),
                    (
                        "opens",
                        ModuleOpenInfo,
                        "openedPackage",
                        PACKAGE,
                        "opensFlagsMask",
                        "opensTo",
                    ),
                    ("uses", ClassEntry, "", ENTRY, "", ""),
                    (
                        "provides",
                        ModuleProvideInfo,
                        "provides",
                        ENTRY,
                        "",
                        "providesWith",
                    ),
                ] {
                    table(false, a, name, l, c)?;
                    let owner = info.builtin();
                    if info == ClassEntry {
                        c.extend([
                            LocalGet(TAIL),
                            LocalGet(ROW),
                            call(w, "writeIndex", INDEX, l)?,
                        ]);
                    } else {
                        entry(ROW, owner, key, desc, l, c)?;
                        if !flags.is_empty() {
                            c.extend([
                                LocalGet(TAIL),
                                LocalGet(ROW),
                                call(owner, flags, "()I", l)?,
                                u2.clone(),
                            ]);
                        }
                        if info == ModuleRequireInfo {
                            entry(ROW, owner, "requiresVersion", OPTIONAL, l, c)?;
                        } else {
                            table(true, owner, targets, l, c)?;
                        }
                    }
                    code::end(CLASS_INDEX, c);
                }
            }
            Kind::ModuleResolution => c.extend([
                LocalGet(TAIL),
                LocalGet(ITEM),
                call(a, "resolutionFlags", "()I", l)?,
                u2.clone(),
            ]),
            Kind::ModuleHashes => {
                entry(ITEM, a, "algorithm", UTF8, l, c)?;
                table(false, a, "hashes", l, c)?;
                let row = ModuleHashInfo.builtin();
                entry(ROW, row, "moduleName", MODULE, l, c)?;
                c.extend([
                    LocalGet(ROW),
                    call(row, "hash", "()[B", l)?,
                    LocalTee(TARGETS),
                    cast(l.classes.load("[B")?),
                    ArrayLen,
                    LocalSet(N),
                ]);
                check_count(N, l, c);
                c.extend([
                    LocalGet(TAIL),
                    LocalGet(N),
                    u2.clone(),
                    LocalGet(TAIL),
                    LocalGet(TARGETS),
                    call(w, "writeBytes", "([B)V", l)?,
                ]);
                code::end(CLASS_INDEX, c);
            }
            _ => unreachable!(),
        }
        c.extend([
            LocalGet(TAIL),
            LocalGet(LENGTH_OFFSET),
            I32Const(4),
            LocalGet(TAIL),
            size.clone(),
            LocalGet(LENGTH_OFFSET),
            I32Sub,
            I32Const(4),
            I32Sub,
            call(w, "patchInt", "(III)V", l)?,
            Br(1),
            End,
        ]);
    }
    Ok(())
}

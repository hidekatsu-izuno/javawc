//! Legacy print job attributes. Stored page ranges are immutable snapshots,
//! so clones can share the snapshot until a setter replaces it.
use super::*;
use crate::wasm::bytecode::documents::{cast, field, throw};

const OWNER: Builtin = Builtin::Desktop(JobAttributes);
const INT: ValType = ValType::I32;
const COPIES: u32 = 0;
const SELECTION: u32 = 1;
const DEST: u32 = 2;
const DIALOG: u32 = 3;
const FILE: u32 = 4;
const MAX: u32 = 5;
const MIN: u32 = 6;
const HANDLING: u32 = 7;
const RANGES: u32 = 8;
const PRINTER: u32 = 9;
const SIDES: u32 = 10;
const FROM: u32 = 11;
const TO: u32 = 12;
const FIRST: u32 = 13;
const LAST: u32 = 14;
pub(super) const FIELDS: &[ValType] = &[
    INT, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT, INT, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT,
    INT, INT, INT,
];

pub(in crate::wasm::bytecode) fn constants(class: Class) -> Option<&'static [&'static str]> {
    Some(match class {
        JobDefaultSelectionType => &["ALL", "RANGE", "SELECTION"],
        JobDestinationType => &["FILE", "PRINTER"],
        JobDialogType => &["COMMON", "NATIVE", "NONE"],
        JobMultipleDocumentHandlingType => &[
            "SEPARATE_DOCUMENTS_COLLATED_COPIES",
            "SEPARATE_DOCUMENTS_UNCOLLATED_COPIES",
        ],
        JobSidesType => &["ONE_SIDED", "TWO_SIDED_LONG_EDGE", "TWO_SIDED_SHORT_EDGE"],
        _ => return None,
    })
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    All,
    Set(u32),
    Read(u32),
    Default(u32),
    Clone,
    Copy,
    Equals,
    Hash,
    Text,
}
impl Method {
    runtime_methods! {
     [pub(in crate::wasm::bytecode::desktop) fn] class, name, descriptor => Self;
     (JobAttributes,"<init>","()V")=>Self::Init,
     (JobAttributes,"<init>"|"set","(Ljava/awt/JobAttributes;)V")=>Self::Copy,
     (JobAttributes,"<init>","(ILjava/awt/JobAttributes$DefaultSelectionType;Ljava/awt/JobAttributes$DestinationType;Ljava/awt/JobAttributes$DialogType;Ljava/lang/String;IILjava/awt/JobAttributes$MultipleDocumentHandlingType;[[ILjava/lang/String;Ljava/awt/JobAttributes$SidesType;)V")=>Self::All,
     (JobAttributes,"clone","()Ljava/lang/Object;")=>Self::Clone,
     (JobAttributes,"equals","(Ljava/lang/Object;)Z")=>Self::Equals,
     (JobAttributes,"hashCode","()I")=>Self::Hash,
     (JobAttributes,"toString",STRING)=>Self::Text,
     (JobAttributes,"getCopies","()I")=>Self::Read(COPIES),
     (JobAttributes,"setCopies","(I)V")=>Self::Set(COPIES),
     (JobAttributes,"setCopiesToDefault","()V")=>Self::Default(COPIES),
     (JobAttributes,"getDefaultSelection","()Ljava/awt/JobAttributes$DefaultSelectionType;")=>Self::Read(SELECTION),
     (JobAttributes,"setDefaultSelection","(Ljava/awt/JobAttributes$DefaultSelectionType;)V")=>Self::Set(SELECTION),
     (JobAttributes,"getDestination","()Ljava/awt/JobAttributes$DestinationType;")=>Self::Read(DEST),
     (JobAttributes,"setDestination","(Ljava/awt/JobAttributes$DestinationType;)V")=>Self::Set(DEST),
     (JobAttributes,"getDialog","()Ljava/awt/JobAttributes$DialogType;")=>Self::Read(DIALOG),
     (JobAttributes,"setDialog","(Ljava/awt/JobAttributes$DialogType;)V")=>Self::Set(DIALOG),
     (JobAttributes,"getFileName","()Ljava/lang/String;")=>Self::Read(FILE),
     (JobAttributes,"setFileName","(Ljava/lang/String;)V")=>Self::Set(FILE),
     (JobAttributes,"getMaxPage","()I")=>Self::Read(MAX),
     (JobAttributes,"setMaxPage","(I)V")=>Self::Set(MAX),
     (JobAttributes,"getMinPage","()I")=>Self::Read(MIN),
     (JobAttributes,"setMinPage","(I)V")=>Self::Set(MIN),
     (JobAttributes,"getMultipleDocumentHandling","()Ljava/awt/JobAttributes$MultipleDocumentHandlingType;")=>Self::Read(HANDLING),
     (JobAttributes,"setMultipleDocumentHandling","(Ljava/awt/JobAttributes$MultipleDocumentHandlingType;)V")=>Self::Set(HANDLING),
     (JobAttributes,"setMultipleDocumentHandlingToDefault","()V")=>Self::Default(HANDLING),
     (JobAttributes,"getPageRanges","()[[I")=>Self::Read(RANGES),
     (JobAttributes,"setPageRanges","([[I)V")=>Self::Set(RANGES),
     (JobAttributes,"getPrinter","()Ljava/lang/String;")=>Self::Read(PRINTER),
     (JobAttributes,"setPrinter","(Ljava/lang/String;)V")=>Self::Set(PRINTER),
     (JobAttributes,"getSides","()Ljava/awt/JobAttributes$SidesType;")=>Self::Read(SIDES),
     (JobAttributes,"setSides","(Ljava/awt/JobAttributes$SidesType;)V")=>Self::Set(SIDES),
     (JobAttributes,"setSidesToDefault","()V")=>Self::Default(SIDES),
     (JobAttributes,"getFromPage","()I")=>Self::Read(FROM),
     (JobAttributes,"setFromPage","(I)V")=>Self::Set(FROM),
     (JobAttributes,"getToPage","()I")=>Self::Read(TO),
     (JobAttributes,"setToPage","(I)V")=>Self::Set(TO),
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init | Self::Default(_) => {
                for (slot, kind, name) in [
                    (COPIES, None, ""),
                    (SELECTION, Some(JobDefaultSelectionType), "ALL"),
                    (DEST, Some(JobDestinationType), "PRINTER"),
                    (DIALOG, Some(JobDialogType), "NATIVE"),
                    (MAX, None, ""),
                    (MIN, None, ""),
                    (
                        HANDLING,
                        Some(JobMultipleDocumentHandlingType),
                        "SEPARATE_DOCUMENTS_UNCOLLATED_COPIES",
                    ),
                    (SIDES, Some(JobSidesType), "ONE_SIDED"),
                ] {
                    if matches!(self,Self::Default(s) if slot!=s) {
                        continue;
                    }
                    receiver(class, c);
                    if let Some(kind) = kind {
                        attributes::constant(kind, name, l, c)?;
                    } else {
                        c.push(W::I32Const(if slot == MAX { i32::MAX } else { 1 }));
                    }
                    c.push(store(class, slot));
                }
            }
            Self::Copy => {
                c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                throw(Builtin::NullPointerException, l, c);
                c.push(W::End);
                for slot in 0..=LAST {
                    receiver(class, c);
                    field(class, slot, 1, c);
                    c.push(store(class, slot));
                }
            }
            Self::Clone => {
                for slot in 0..=LAST {
                    field(class, slot, 0, c);
                }
                c.push(W::StructNew(class));
            }
            Self::All => {
                for slot in 0..=SIDES {
                    if slot == RANGES {
                        c.extend([
                            W::LocalGet(0),
                            W::LocalGet(slot + 1),
                            W::Call(virtual_call(OWNER, "setPageRanges", "([[I)V", l)?),
                        ]);
                    } else {
                        set(class, slot, slot + 1, l, c);
                    }
                }
            }
            Self::Set(RANGES) | Self::Read(RANGES) => {
                return ranges(class, matches!(self, Self::Set(_)), l, c);
            }
            Self::Set(s) => set(class, s, 1, l, c),
            Self::Read(s @ (FROM | TO)) => {
                field(class, s, 0, c);
                c.push(W::If(BlockType::Result(INT)));
                field(class, s, 0, c);
                c.push(W::Else);
                let other = if s == FROM { TO } else { FROM };
                field(class, other, 0, c);
                field(class, RANGES, 0, c);
                c.extend([W::RefIsNull, W::I32Or, W::If(BlockType::Result(INT))]);
                if s == TO {
                    field(class, FROM, 0, c);
                    field(class, MIN, 0, c);
                    field(class, FROM, 0, c);
                    c.push(W::Select);
                } else {
                    field(class, MIN, 0, c);
                }
                c.push(W::Else);
                field(class, if s == TO { LAST } else { FIRST }, 0, c);
                c.extend([W::End, W::End]);
            }
            Self::Read(s) => field(class, s, 0, c),
            Self::Equals => return equal(class, l, c),
            Self::Hash | Self::Text => return describe(class, matches!(self, Self::Text), l, c),
        }
        Ok(vec![])
    }
}

fn receiver(class: u32, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(0), cast(class)]);
}
fn store(class: u32, slot: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: slot,
    }
}

fn reject<R: Read + Seek>(slot: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let name = [
        "copies",
        "defaultSelection",
        "destination",
        "dialog",
        "fileName",
        "maxPage",
        "minPage",
        "multipleDocumentHandling",
        "pageRanges",
        "printer",
        "sides",
        "fromPage",
        "toPage",
    ][slot as usize];
    c.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        literal(&format!("Invalid value for attribute {name}"), l),
        c,
    );
    c.push(W::End);
}

fn set<R: Read + Seek>(
    class: u32,
    slot: u32,
    arg: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    match slot {
        FILE | PRINTER => {}
        COPIES | MAX | MIN | FROM | TO => {
            c.extend([W::LocalGet(arg), W::I32Const(0), W::I32LeS]);
            if slot != COPIES {
                for bound in [MIN, MAX] {
                    if bound == slot {
                        continue;
                    }
                    c.push(W::LocalGet(arg));
                    field(class, bound, 0, c);
                    c.extend([if bound == MIN { W::I32LtS } else { W::I32GtS }, W::I32Or]);
                }
                if matches!(slot, FROM | TO) {
                    let other = if slot == FROM { TO } else { FROM };
                    field(class, other, 0, c);
                    c.extend([W::I32Eqz, W::I32Eqz, W::LocalGet(arg)]);
                    field(class, other, 0, c);
                    c.extend([
                        if slot == FROM { W::I32GtS } else { W::I32LtS },
                        W::I32And,
                        W::I32Or,
                    ]);
                }
            }
            reject(slot, l, c);
        }
        _ => {
            c.extend([W::LocalGet(arg), W::RefIsNull]);
            reject(slot, l, c);
        }
    }
    receiver(class, c);
    c.extend([W::LocalGet(arg), store(class, slot)]);
}

fn ranges<R: Read + Seek>(
    class: u32,
    set: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let ints = l.classes.load("[I")?;
    let matrix = l.classes.load("[[I")?;
    let pair = W::ArrayNewFixed {
        array_type_index: ints,
        array_size: 2,
    };
    if set {
        c.extend([W::LocalGet(1), W::RefIsNull]);
        reject(RANGES, l, c);
        c.extend([W::LocalGet(1), cast(matrix), W::ArrayLen, W::I32Eqz]);
        reject(RANGES, l, c);
    } else {
        field(class, RANGES, 0, c);
        c.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
        for name in ["getFromPage", "getToPage"] {
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(OWNER, name, "()I", l)?),
            ]);
        }
        c.extend([
            pair.clone(),
            W::ArrayNewFixed {
                array_type_index: matrix,
                array_size: 1,
            },
            W::Return,
            W::End,
        ]);
    }
    // 1 source, 2 snapshot, 3 current row, 4 index, 5 previous end.
    c.extend([
        W::LocalGet(1),
        cast(matrix),
        W::ArrayLen,
        l.new_array(matrix),
        W::LocalSet(2),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        cast(matrix),
        W::LocalGet(4),
        W::ArrayGet(matrix),
        W::LocalSet(3),
    ]);
    let endpoint = |i, c: &mut Vec<W<'static>>| {
        c.extend([
            W::LocalGet(3),
            cast(ints),
            W::I32Const(i),
            W::ArrayGet(ints),
        ])
    };
    if set {
        c.extend([W::LocalGet(3), W::RefIsNull]);
        reject(RANGES, l, c);
        c.extend([
            W::LocalGet(3),
            cast(ints),
            W::ArrayLen,
            W::I32Const(2),
            W::I32Ne,
        ]);
        reject(RANGES, l, c);
        endpoint(0, c);
        c.extend([W::LocalGet(5), W::I32LeS]);
        endpoint(0, c);
        field(class, MIN, 0, c);
        c.extend([W::I32LtS, W::I32Or]);
        endpoint(1, c);
        c.push(W::LocalTee(5));
        endpoint(0, c);
        c.extend([W::I32LtS, W::I32Or, W::LocalGet(5)]);
        field(class, MAX, 0, c);
        c.extend([W::I32GtS, W::I32Or]);
        reject(RANGES, l, c);
    }
    c.extend([W::LocalGet(2), cast(matrix), W::LocalGet(4)]);
    endpoint(0, c);
    endpoint(1, c);
    c.extend([
        pair,
        W::ArraySet(matrix),
        W::LocalGet(4),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(4),
        W::LocalGet(1),
        cast(matrix),
        W::ArrayLen,
        W::I32LtU,
        W::BrIf(0),
        W::End,
    ]);
    if set {
        receiver(class, c);
        c.extend([W::LocalGet(2), store(class, RANGES)]);
        receiver(class, c);
        c.extend([
            W::LocalGet(2),
            cast(matrix),
            W::I32Const(0),
            W::ArrayGet(matrix),
            cast(ints),
            W::I32Const(0),
            W::ArrayGet(ints),
            store(class, FIRST),
        ]);
        receiver(class, c);
        c.extend([W::LocalGet(5), store(class, LAST)]);
        Ok(vec![PAYLOAD, PAYLOAD, INT, INT])
    } else {
        c.push(W::LocalGet(2));
        Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, INT])
    }
}

fn equal<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    c.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::If(BlockType::Result(INT)),
        W::I32Const(1),
    ]);
    for slot in 0..=LAST {
        field(class, slot, 0, c);
        field(class, slot, 1, c);
        c.push(match slot {
            RANGES | PRINTER | FILE => W::Call(static_call(
                class,
                Builtin::Objects,
                if slot == RANGES {
                    "deepEquals"
                } else {
                    "equals"
                },
                "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                l,
            )?),
            _ if FIELDS[slot as usize] == INT => W::I32Eq,
            _ => W::RefEq,
        });
        c.push(W::I32And);
    }
    c.extend([W::Else, W::I32Const(0), W::End]);
    Ok(vec![])
}

fn describe<R: Read + Seek>(
    class: u32,
    text: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let matrix = l.classes.load("[[I")?;
    let ints = l.classes.load("[I")?;
    // 1 ranges, 2 row, 3 formatted ranges or endpoint sum.
    let number = if text {
        c.extend([
            literal("[", l),
            W::LocalSet(3),
            W::LocalGet(0),
            W::Call(virtual_call(OWNER, "getPageRanges", "()[[I", l)?),
        ]);
        Some(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(I)Ljava/lang/String;",
            l,
        )?)
    } else {
        field(class, RANGES, 0, c);
        None
    };
    c.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
    ]);
    if text {
        c.extend([
            literal(",", l),
            literal("", l),
            W::LocalGet(2),
            W::TypedSelect(PAYLOAD),
        ]);
    }
    for endpoint in 0..2 {
        c.extend([
            W::LocalGet(1),
            cast(matrix),
            W::LocalGet(2),
            W::ArrayGet(matrix),
            cast(ints),
            W::I32Const(endpoint),
            W::ArrayGet(ints),
        ]);
        if let Some(call) = number {
            c.push(W::Call(call));
            if endpoint == 0 {
                c.push(literal(":", l));
            }
        } else {
            c.push(W::I32Add);
        }
    }
    if text {
        c.push(W::Call(l.concatenate_strings(5)));
    }
    c.extend([
        W::LocalSet(3),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(2),
        W::LocalGet(1),
        cast(matrix),
        W::ArrayLen,
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::End,
    ]);
    if let Some(number) = number {
        let object = static_call(
            class,
            Builtin::String,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?;
        for (slot, label) in [
            (COPIES, "copies="),
            (SELECTION, ",defaultSelection="),
            (DEST, ",destination="),
            (DIALOG, ",dialog="),
            (FILE, ",fileName="),
            (FROM, ",fromPage="),
            (MAX, ",maxPage="),
            (MIN, ",minPage="),
            (HANDLING, ",multiple-document-handling="),
            (RANGES, ",page-ranges="),
            (PRINTER, "],printer="),
            (SIDES, ",sides="),
            (TO, ",toPage="),
        ] {
            c.push(literal(label, l));
            if slot == RANGES {
                c.push(W::LocalGet(3));
                continue;
            }
            if matches!(slot, FROM | TO) {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        OWNER,
                        if slot == FROM {
                            "getFromPage"
                        } else {
                            "getToPage"
                        },
                        "()I",
                        l,
                    )?),
                ]);
            } else {
                field(class, slot, 0, c);
            }
            c.push(W::Call(if FIELDS[slot as usize] == INT {
                number
            } else {
                object
            }));
        }
        c.push(W::Call(l.concatenate_strings(26)));
    } else {
        c.push(W::I32Const(0));
        for slot in [COPIES, FROM, MAX, MIN, FIRST, LAST, TO] {
            field(class, slot, 0, c);
            c.push(W::I32Add);
        }
        c.extend([
            W::I32Const(31 << 21),
            W::I32Mul,
            W::LocalGet(3),
            W::I32Const(31 << 11),
            W::I32Mul,
            W::I32Xor,
        ]);
        for (slot, shift) in [
            (FILE, 0),
            (PRINTER, 0),
            (SELECTION, 6),
            (DEST, 5),
            (DIALOG, 3),
            (HANDLING, 2),
            (SIDES, 0),
        ] {
            field(class, slot, 0, c);
            c.extend([
                W::Call(static_call(
                    class,
                    Builtin::Objects,
                    "hashCode",
                    "(Ljava/lang/Object;)I",
                    l,
                )?),
                W::I32Const(shift),
                W::I32Shl,
                W::I32Xor,
            ]);
        }
    }
    Ok(vec![PAYLOAD, INT, if text { PAYLOAD } else { INT }])
}

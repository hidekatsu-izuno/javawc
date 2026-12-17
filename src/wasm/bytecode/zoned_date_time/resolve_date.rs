//! Resolve fields in the caller's Map. Keep reads, removals and validation
//! ordered: a partial result or an exception exposes the remaining fields.
use super::*;
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{boxing::Primitive, collections, documents::nonnull};
use W::*;

pub(in crate::wasm::bytecode) const DESC: &str =
    "(Ljava/util/Map;Ljava/time/format/ResolverStyle;)Ljava/time/chrono/ChronoLocalDate;";
const MAP: Builtin = Builtin::Collections(collections::Class::Map);
const LIST: Builtin = Builtin::Collections(collections::Class::List);
const LONG: Builtin = Builtin::Wrapper(Primitive::Long);
const MATH: Builtin = Builtin::Language(crate::wasm::bytecode::language::Class::Math);
const API: Builtin = Chronology.builtin();
const DATE: Builtin = Builtin::LocalDate(local_date::Class::Chrono);
const OBJ: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const YMD: &str = "(III)Ljava/time/chrono/ChronoLocalDate;";
const YD: &str = "(II)Ljava/time/chrono/ChronoLocalDate;";
const YEAR: &str = "YEAR";
const MONTH: &str = "MONTH_OF_YEAR";
const DAY: &str = "DAY_OF_MONTH";
const ORD: &str = "DAY_OF_YEAR";
const YOE: &str = "YEAR_OF_ERA";
const ERA: &str = "ERA";
const PM: &str = "PROLEPTIC_MONTH";
const DOW: &str = "DAY_OF_WEEK";
const EMPTY: BlockType = BlockType::Empty;
const INT: BlockType = BlockType::Result(ValType::I32);

pub(in crate::wasm::bytecode) fn delegate<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let method = MethodRef {
        class: AbstractChronology.builtin().name().into(),
        name: "resolveDate".into(),
        descriptor: DESC.into(),
    };
    code.extend([
        LocalGet(0),
        LocalGet(1),
        LocalGet(2),
        Call(linker.special_call(class, &method, false)?.0),
    ]);
    Ok(())
}

// The bridge and covariant methods all share the AbstractChronology body.
const TMP: u32 = 3;
const DATE_REF: u32 = 4;
const ERA_REF: u32 = 5;
const YOE_REF: u32 = 6;
const OLD: u32 = 7;
const STRICT: u32 = 8;
const SMART: u32 = 9;
const LENIENT: u32 = 10;
const Y: u32 = 11;
const M: u32 = 12;
const D: u32 = 13;
const ERA_YEAR: u32 = 14;
// 0 = normal field resolution, 1 = era + month/day, 2 = era + day-of-year.
const JAPANESE: u32 = 15;
const VALUE: u32 = 16;
const MONTHS: u32 = 17;
const DAYS: u32 = 18;
const WEEKS: u32 = 19;
const PREVIOUS: u32 = 20;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    locals: &mut Vec<ValType>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    locals.extend([PAYLOAD; 5]);
    locals.extend([ValType::I32; 8]);
    locals.extend([ValType::I64; 5]);
    nonnull(1, l, c);
    Resolver { class, l, c }.resolve()
}
struct Resolver<'a, R: Read + Seek> {
    class: u32,
    l: &'a mut Linker<R>,
    c: &'a mut Vec<W<'static>>,
}
impl<R: Read + Seek> Resolver<'_, R> {
    fn call(&mut self, owner: Builtin, name: &str, desc: &str) -> Result<()> {
        self.c.push(Call(virtual_call(owner, name, desc, self.l)?));
        Ok(())
    }
    fn static_call(&mut self, owner: Builtin, name: &str, desc: &str) -> Result<()> {
        self.c.push(Call(instant::static_call(
            self.class, owner, name, desc, self.l,
        )?));
        Ok(())
    }
    fn constant(&mut self, owner: Builtin, name: &str) {
        let f = self.l.object_constant(owner, name);
        self.c
            .extend([Call(self.l.initialize(f.owner)), GlobalGet(f.index)]);
    }
    fn key(&mut self, k: &str) {
        self.c.push(LocalGet(1));
        self.constant(Builtin::ChronoField, k);
    }
    fn read(&mut self, k: &str, remove: bool) -> Result<()> {
        self.key(k);
        self.call(MAP, if remove { "remove" } else { "get" }, OBJ)
    }
    fn has(&mut self, k: &str) -> Result<()> {
        self.key(k);
        self.call(MAP, "containsKey", "(Ljava/lang/Object;)Z")
    }
    fn unbox(&mut self) -> Result<()> {
        self.c.push(LocalSet(TMP));
        nonnull(TMP, self.l, self.c);
        self.c.push(LocalGet(TMP));
        let ty = self.l.classes.load_builtin(LONG);
        self.l.checked_cast(ty, TMP, self.c);
        self.call(LONG, "longValue", "()J")
    }
    fn range(&mut self, k: &str) -> Result<()> {
        self.c.push(LocalGet(0));
        self.constant(Builtin::ChronoField, k);
        self.call(
            API,
            "range",
            "(Ljava/time/temporal/ChronoField;)Ljava/time/temporal/ValueRange;",
        )
    }
    fn check(&mut self, k: &str) -> Result<()> {
        self.constant(Builtin::ChronoField, k);
        self.call(
            Builtin::ValueRange,
            "checkValidIntValue",
            "(JLjava/time/temporal/TemporalField;)I",
        )
    }
    fn take(&mut self, k: &str) -> Result<()> {
        self.range(k)?;
        self.read(k, true)?;
        self.unbox()?;
        self.check(k)
    }
    fn offset(&mut self, k: &str, index: u32) -> Result<()> {
        self.read(k, true)?;
        self.unbox()?;
        self.c.push(I64Const(1));
        self.static_call(MATH, "subtractExact", "(JJ)J")?;
        self.c.push(LocalSet(index));
        Ok(())
    }
    fn field(&mut self, k: &str) -> Result<()> {
        self.c.push(LocalGet(DATE_REF));
        self.constant(Builtin::ChronoField, k);
        self.call(
            Builtin::Temporal(temporal::Class::Accessor),
            "get",
            "(Ljava/time/temporal/TemporalField;)I",
        )
    }
    fn plus(&mut self, unit: &str) -> Result<()> {
        self.constant(Builtin::ChronoUnit, unit);
        self.call(
            DATE,
            "plus",
            "(JLjava/time/temporal/TemporalUnit;)Ljava/time/chrono/ChronoLocalDate;",
        )
    }
    fn put(&mut self) -> Result<()> {
        self.call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        )?;
        self.c.push(Drop);
        Ok(())
    }
    fn error(&mut self, n: u32) {
        self.c
            .extend([Call(self.l.concatenate_strings(n)), LocalSet(TMP)]);
        exceptions::throw_new_with_message(
            self.l.exception(Builtin::DateTimeException),
            LocalGet(TMP),
            self.c,
        );
    }
    fn word(&mut self, s: &str) {
        self.c.push(Call(concat::word(s, self.l)));
    }
    fn long_text(&mut self, i: u32) -> Result<()> {
        self.c.push(LocalGet(i));
        self.static_call(LONG, "toString", "(J)Ljava/lang/String;")
    }
    fn add(&mut self, k: &str) -> Result<()> {
        self.c.push(LocalSet(VALUE));
        self.read(k, false)?;
        self.c
            .extend([LocalTee(OLD), RefIsNull, I32Eqz, If(EMPTY), LocalGet(OLD)]);
        self.unbox()?;
        self.c
            .extend([LocalTee(PREVIOUS), LocalGet(VALUE), I64Ne, If(EMPTY)]);
        let name = match k {
            YEAR => "Year",
            MONTH => "MonthOfYear",
            _ => unreachable!(),
        };
        self.word(&format!("Conflict found: {name} "));
        self.long_text(PREVIOUS)?;
        self.word(&format!(" differs from {name} "));
        self.long_text(VALUE)?;
        self.error(4);
        self.c.extend([End, End]);
        self.key(k);
        self.c.push(LocalGet(VALUE));
        self.static_call(LONG, "valueOf", "(J)Ljava/lang/Long;")?;
        self.put()
    }
    fn resolve(&mut self) -> Result<()> {
        self.has("EPOCH_DAY")?;
        self.c.extend([If(EMPTY), LocalGet(0)]);
        self.read("EPOCH_DAY", true)?;
        self.unbox()?;
        self.call(API, "dateEpochDay", "(J)Ljava/time/chrono/ChronoLocalDate;")?;
        self.c.extend([Return, End]);
        for (name, i) in [("STRICT", STRICT), ("SMART", SMART), ("LENIENT", LENIENT)] {
            self.c.push(LocalGet(2));
            self.constant(ResolverStyle.builtin(), name);
            self.c.extend([RefEq, LocalSet(i)]);
        }
        self.month()?;
        let jp = self
            .l
            .classes
            .load_builtin(local_date::Class::JapaneseChronology.builtin());
        let iso = self.l.classes.load_builtin(IsoChronology.builtin());
        self.c.extend([
            LocalGet(0),
            RefTestNonNull(HeapType::Concrete(jp)),
            If(EMPTY),
        ]);
        self.japanese()?;
        self.c.extend([
            Else,
            LocalGet(0),
            RefTestNonNull(HeapType::Concrete(iso)),
            If(EMPTY),
        ]);
        self.iso_era()?;
        self.c.push(Else);
        self.era()?;
        self.c.extend([End, End]);
        self.if_date_field(YEAR)?;
        self.if_date_field(MONTH)?;
        self.if_date_field(DAY)?;
        self.ymd()?;
        self.c.push(End);
        self.aligned(true)?;
        self.c.push(End);
        self.if_date_field(ORD)?;
        self.yd()?;
        self.c.push(End);
        self.aligned(false)?;
        self.c.extend([End, RefNull(NULL_REF)]);
        Ok(())
    }
    // An already selected Japanese era date takes priority over aligned
    // weeks. Do not query the Map again or consume an unrelated YEAR.
    fn if_date_field(&mut self, key: &str) -> Result<()> {
        self.c.extend([LocalGet(JAPANESE), If(INT)]);
        if key == MONTH {
            self.c.extend([LocalGet(JAPANESE), I32Const(1), I32Eq]);
        } else {
            self.c.push(I32Const(1));
        }
        self.c.push(Else);
        self.has(key)?;
        self.c.extend([End, If(EMPTY)]);
        Ok(())
    }
    fn month(&mut self) -> Result<()> {
        self.read(PM, true)?;
        self.c
            .extend([LocalTee(TMP), RefIsNull, I32Eqz, If(EMPTY), LocalGet(TMP)]);
        self.unbox()?;
        self.c
            .extend([LocalSet(VALUE), LocalGet(LENIENT), I32Eqz, If(EMPTY)]);
        self.constant(Builtin::ChronoField, PM);
        self.c.push(LocalGet(VALUE));
        self.call(Builtin::ChronoField, "checkValidValue", "(J)J")?;
        let iso = self.l.classes.load_builtin(IsoChronology.builtin());
        self.c.extend([
            Drop,
            End,
            LocalGet(0),
            RefTestNonNull(HeapType::Concrete(iso)),
            If(EMPTY),
            LocalGet(VALUE),
            LocalSet(MONTHS),
            LocalGet(MONTHS),
            I64Const(12),
            I64RemS,
            I64Const(12),
            I64Add,
            I64Const(12),
            I64RemS,
            I64Const(1),
            I64Add,
        ]);
        self.add(MONTH)?;
        self.c.extend([LocalGet(MONTHS), I64Const(12)]);
        self.static_call(MATH, "floorDiv", "(JJ)J")?;
        self.add(YEAR)?;
        self.c.extend([Else, LocalGet(0)]);
        self.call(API, "dateNow", "()Ljava/time/chrono/ChronoLocalDate;")?;
        for (k, v) in [(DAY, I64Const(1)), (PM, LocalGet(VALUE))] {
            self.constant(Builtin::ChronoField, k);
            self.c.push(v);
            self.call(
                DATE,
                "with",
                "(Ljava/time/temporal/TemporalField;J)Ljava/time/chrono/ChronoLocalDate;",
            )?;
        }
        self.c.push(LocalSet(DATE_REF));
        for k in [MONTH, YEAR] {
            self.field(k)?;
            self.c.push(I64ExtendI32S);
            self.add(k)?;
        }
        self.c.extend([End, End]);
        Ok(())
    }
    fn validate_era(&mut self) -> Result<()> {
        self.has(ERA)?;
        self.c.push(If(EMPTY));
        self.range(ERA)?;
        self.read(ERA, false)?;
        self.unbox()?;
        self.constant(Builtin::ChronoField, ERA);
        self.call(
            Builtin::ValueRange,
            "checkValidValue",
            "(JLjava/time/temporal/TemporalField;)J",
        )?;
        self.c.extend([Drop, End]);
        Ok(())
    }
    fn restore_year(&mut self) -> Result<()> {
        self.key(YOE);
        self.c.push(LocalGet(YOE_REF));
        self.put()
    }
    fn iso_era(&mut self) -> Result<()> {
        self.read(YOE, true)?;
        self.c.extend([LocalTee(YOE_REF), RefIsNull, If(EMPTY)]);
        self.validate_era()?;
        self.c.extend([Else, LocalGet(YOE_REF)]);
        self.unbox()?;
        self.c
            .extend([LocalSet(DAYS), LocalGet(LENIENT), I32Eqz, If(EMPTY)]);
        self.constant(Builtin::ChronoField, YOE);
        self.c.push(LocalGet(DAYS));
        self.call(Builtin::ChronoField, "checkValidValue", "(J)J")?;
        self.c.extend([Drop, End, Block(EMPTY)]);
        self.read(ERA, true)?;
        self.c.extend([LocalTee(ERA_REF), RefIsNull, If(INT)]);
        self.read(YEAR, false)?;
        self.c.extend([
            LocalTee(TMP),
            RefIsNull,
            If(INT),
            LocalGet(STRICT),
            If(EMPTY),
        ]);
        self.restore_year()?;
        self.c
            .extend([Br(3), End, I32Const(1), Else, LocalGet(TMP)]);
        self.unbox()?;
        self.c
            .extend([I64Const(0), I64GtS, End, Else, LocalGet(ERA_REF)]);
        self.unbox()?;
        self.c
            .extend([LocalTee(VALUE), I64Const(1), I64GtU, If(EMPTY)]);
        self.word("Invalid value for era: ");
        self.long_text(VALUE)?;
        self.error(2);
        self.c.extend([
            End,
            LocalGet(VALUE),
            I32WrapI64,
            End,
            If(BlockType::Result(ValType::I64)),
            LocalGet(DAYS),
            Else,
            I64Const(1),
            LocalGet(DAYS),
        ]);
        self.static_call(MATH, "subtractExact", "(JJ)J")?;
        self.c.push(End);
        self.add(YEAR)?;
        self.c.extend([End, End]);
        Ok(())
    }
    fn checked_era(&mut self) -> Result<()> {
        self.c.push(LocalGet(0));
        self.range(ERA)?;
        self.c.push(LocalGet(ERA_REF));
        self.unbox()?;
        self.check(ERA)?;
        self.call(API, "eraOf", "(I)Ljava/time/chrono/Era;")?;
        self.c.push(LocalSet(ERA_REF));
        Ok(())
    }
    fn checked_year(&mut self) -> Result<()> {
        self.range(YOE)?;
        self.c.push(LocalGet(YOE_REF));
        self.unbox()?;
        self.check(YOE)?;
        self.c.push(LocalSet(ERA_YEAR));
        Ok(())
    }
    fn latest(&mut self) -> Result<()> {
        self.c.push(LocalGet(0));
        self.call(API, "eras", "()Ljava/util/List;")?;
        self.c.push(LocalTee(TMP));
        self.call(LIST, "size", "()I")?;
        self.c.extend([
            LocalTee(D),
            If(EMPTY),
            LocalGet(TMP),
            LocalGet(D),
            I32Const(1),
            I32Sub,
        ]);
        self.call(LIST, "get", "(I)Ljava/lang/Object;")?;
        self.c.extend([LocalSet(ERA_REF), End]);
        Ok(())
    }
    fn era(&mut self) -> Result<()> {
        self.read(YOE, true)?;
        self.c.extend([LocalTee(YOE_REF), RefIsNull, If(EMPTY)]);
        self.validate_era()?;
        self.c.push(Else);
        self.read(ERA, true)?;
        self.c.extend([
            LocalSet(ERA_REF),
            LocalGet(LENIENT),
            If(EMPTY),
            LocalGet(YOE_REF),
        ]);
        self.unbox()?;
        self.static_call(MATH, "toIntExact", "(J)I")?;
        self.c.extend([LocalSet(ERA_YEAR), Else]);
        self.checked_year()?;
        self.c
            .extend([End, Block(EMPTY), LocalGet(ERA_REF), RefIsNull, If(EMPTY)]);
        self.has(YEAR)?;
        self.c.extend([If(EMPTY), LocalGet(0)]);
        self.range(YEAR)?;
        self.read(YEAR, false)?;
        self.unbox()?;
        self.check(YEAR)?;
        self.c.push(I32Const(1));
        self.call(API, "dateYearDay", YD)?;
        self.call(DATE, "getEra", "()Ljava/time/chrono/Era;")?;
        self.c
            .extend([LocalSet(ERA_REF), Else, LocalGet(STRICT), If(EMPTY)]);
        self.restore_year()?;
        self.c.extend([Br(3), End]);
        self.latest()?;
        self.c.extend([End, Else]);
        self.checked_era()?;
        self.c.extend([
            End,
            LocalGet(ERA_REF),
            RefIsNull,
            If(INT),
            LocalGet(ERA_YEAR),
            Else,
            LocalGet(0),
            LocalGet(ERA_REF),
            LocalGet(ERA_YEAR),
        ]);
        self.call(API, "prolepticYear", "(Ljava/time/chrono/Era;I)I")?;
        self.c.extend([End, I64ExtendI32S]);
        self.add(YEAR)?;
        self.c.extend([End, End]);
        Ok(())
    }
    fn japanese(&mut self) -> Result<()> {
        self.read(ERA, false)?;
        self.c
            .extend([LocalTee(ERA_REF), RefIsNull, I32Eqz, If(EMPTY)]);
        self.checked_era()?;
        self.c.push(End);
        self.read(YOE, false)?;
        self.c
            .extend([LocalTee(YOE_REF), RefIsNull, I32Eqz, If(EMPTY)]);
        self.checked_year()?;
        self.c.extend([LocalGet(ERA_REF), RefIsNull, If(EMPTY)]);
        self.has(YEAR)?;
        self.c.extend([LocalGet(STRICT), I32Or, I32Eqz, If(EMPTY)]);
        self.latest()?;
        self.c
            .extend([End, End, LocalGet(ERA_REF), RefIsNull, I32Eqz, If(EMPTY)]);
        // Japanese year-of-era is resolved only when a date can be built.
        self.has(MONTH)?;
        self.c.push(If(INT));
        self.has(DAY)?;
        self.c
            .extend([Else, I32Const(0), End, If(INT), I32Const(1), Else]);
        self.has(ORD)?;
        self.c
            .extend([I32Const(1), I32Shl, End, LocalTee(JAPANESE), If(EMPTY)]);
        for k in [ERA, YOE] {
            self.read(k, true)?;
            self.c.push(Drop);
        }
        self.c.push(LocalGet(ERA_REF));
        self.call(local_date::Class::Era.builtin(), "getValue", "()I")?;
        self.c.push(LocalSet(D));
        for era in -1..=3 {
            let start = crate::wasm::archive_runtime::chrono::japanese::year(era, 1).unwrap();
            self.c.extend([
                LocalGet(D),
                I32Const(era as i32),
                I32Eq,
                If(EMPTY),
                I32Const(start as i32 - 1),
                LocalGet(ERA_YEAR),
                I32Add,
                LocalSet(Y),
                End,
            ]);
        }
        self.c.extend([End, End, End]);
        Ok(())
    }
    fn year(&mut self) -> Result<()> {
        self.c.extend([LocalGet(JAPANESE), I32Eqz, If(EMPTY)]);
        self.take(YEAR)?;
        self.c.extend([LocalSet(Y), End]);
        Ok(())
    }
    fn yd(&mut self) -> Result<()> {
        self.year()?;
        self.c.extend([LocalGet(LENIENT), If(EMPTY)]);
        self.offset(ORD, DAYS)?;
        self.c.extend([LocalGet(0), LocalGet(Y), I32Const(1)]);
        self.call(API, "dateYearDay", YD)?;
        self.c.push(LocalGet(DAYS));
        self.plus("DAYS")?;
        self.c.extend([Return, End]);
        self.take(ORD)?;
        self.c.extend([
            LocalSet(D),
            LocalGet(JAPANESE),
            If(EMPTY),
            LocalGet(0),
            LocalGet(ERA_REF),
            LocalGet(ERA_YEAR),
            LocalGet(D),
        ]);
        self.call(
            API,
            "dateYearDay",
            "(Ljava/time/chrono/Era;II)Ljava/time/chrono/ChronoLocalDate;",
        )?;
        self.c
            .extend([Return, End, LocalGet(0), LocalGet(Y), LocalGet(D)]);
        self.call(API, "dateYearDay", YD)?;
        self.c.push(Return);
        Ok(())
    }
    fn ymd(&mut self) -> Result<()> {
        self.year()?;
        self.c.extend([LocalGet(LENIENT), If(EMPTY)]);
        self.offset(MONTH, MONTHS)?;
        self.offset(DAY, DAYS)?;
        self.c
            .extend([LocalGet(0), LocalGet(Y), I32Const(1), I32Const(1)]);
        self.call(API, "date", YMD)?;
        self.c.push(LocalGet(MONTHS));
        self.plus("MONTHS")?;
        self.c.push(LocalGet(DAYS));
        self.plus("DAYS")?;
        self.c.extend([Return, End]);
        self.take(MONTH)?;
        self.c.push(LocalSet(M));
        self.take(DAY)?;
        self.c.extend([
            LocalSet(D),
            LocalGet(SMART),
            I32Eqz,
            If(EMPTY),
            LocalGet(JAPANESE),
            If(EMPTY),
            LocalGet(0),
            LocalGet(ERA_REF),
            LocalGet(ERA_YEAR),
            LocalGet(M),
            LocalGet(D),
        ]);
        self.call(
            API,
            "date",
            "(Ljava/time/chrono/Era;III)Ljava/time/chrono/ChronoLocalDate;",
        )?;
        self.c.extend([
            Return,
            End,
            LocalGet(0),
            LocalGet(Y),
            LocalGet(M),
            LocalGet(D),
        ]);
        self.call(API, "date", YMD)?;
        self.c.extend([Return, End, Block(EMPTY)]);
        // SMART retries only DateTimeException, and only at the last valid day.
        exceptions::open_catch(self.c);
        self.c
            .extend([LocalGet(0), LocalGet(Y), LocalGet(M), LocalGet(D)]);
        self.call(API, "date", YMD)?;
        self.c.extend([LocalSet(DATE_REF), Br(2)]);
        exceptions::close_catch(self.c);
        let error = self.l.exception(Builtin::DateTimeException);
        self.c.extend([
            LocalTee(TMP),
            RefTestNonNull(HeapType::Concrete(error)),
            I32Eqz,
            If(EMPTY),
            LocalGet(TMP),
            Throw(TAG),
            End,
            LocalGet(0),
            LocalGet(Y),
            LocalGet(M),
            I32Const(1),
        ]);
        self.call(API, "date", YMD)?;
        self.c.push(LocalTee(DATE_REF));
        self.constant(Builtin::ChronoField, DAY);
        self.c.push(LocalGet(DATE_REF));
        self.call(DATE, "lengthOfMonth", "()I")?;
        self.c.push(I64ExtendI32S);
        self.call(
            DATE,
            "with",
            "(Ljava/time/temporal/TemporalField;J)Ljava/time/chrono/ChronoLocalDate;",
        )?;
        self.c.extend([
            LocalSet(DATE_REF),
            End,
            LocalGet(JAPANESE),
            LocalGet(ERA_YEAR),
            I32Const(1),
            I32GtS,
            I32And,
            If(EMPTY),
            LocalGet(DATE_REF),
        ]);
        self.call(DATE, "getEra", "()Ljava/time/chrono/Era;")?;
        self.c.extend([LocalGet(ERA_REF), RefEq, I32Eqz, If(EMPTY)]);
        self.field(YOE)?;
        self.c.extend([I32Const(1), I32GtS, If(EMPTY)]);
        self.word("Invalid YearOfEra for Era: ");
        self.c.push(LocalGet(ERA_REF));
        self.call(Builtin::Object, "toString", GET_ID)?;
        self.word(" ");
        self.c.extend([LocalGet(ERA_YEAR), I64ExtendI32S]);
        self.static_call(LONG, "toString", "(J)Ljava/lang/String;")?;
        self.error(4);
        self.c.extend([End, End, End, LocalGet(DATE_REF), Return]);
        Ok(())
    }
    fn aligned(&mut self, month: bool) -> Result<()> {
        let (week, day) = if month {
            ("ALIGNED_WEEK_OF_MONTH", "ALIGNED_DAY_OF_WEEK_IN_MONTH")
        } else {
            ("ALIGNED_WEEK_OF_YEAR", "ALIGNED_DAY_OF_WEEK_IN_YEAR")
        };
        self.has(week)?;
        self.c.push(If(EMPTY));
        self.has(day)?;
        self.c.extend([LocalTee(D), If(INT), I32Const(1), Else]);
        self.has(DOW)?;
        self.c.extend([End, If(EMPTY)]);
        self.take(YEAR)?;
        self.c.extend([LocalSet(Y), LocalGet(LENIENT), If(EMPTY)]);
        if month {
            self.offset(MONTH, MONTHS)?;
        }
        self.offset(week, WEEKS)?;
        self.c.extend([LocalGet(D), If(EMPTY)]);
        self.offset(day, DAYS)?;
        self.c.push(Else);
        self.offset(DOW, DAYS)?;
        self.c.extend([End, LocalGet(0), LocalGet(Y), I32Const(1)]);
        if month {
            self.c.push(I32Const(1));
            self.call(API, "date", YMD)?;
            self.c.push(LocalGet(MONTHS));
            self.plus("MONTHS")?;
        } else {
            self.call(API, "dateYearDay", YD)?;
        }
        self.c.push(LocalGet(WEEKS));
        self.plus("WEEKS")?;
        self.c.extend([
            LocalSet(DATE_REF),
            LocalGet(D),
            If(EMPTY),
            LocalGet(DATE_REF),
            LocalGet(DAYS),
        ]);
        self.plus("DAYS")?;
        self.c.extend([Return, End]);
        // OpenJDK passes day-of-week minus one into resolveAligned.
        self.c.extend([
            LocalGet(DAYS),
            I64Const(7),
            I64GtS,
            If(EMPTY),
            LocalGet(DATE_REF),
            LocalGet(DAYS),
            I64Const(1),
            I64Sub,
            I64Const(7),
            I64DivS,
        ]);
        self.plus("WEEKS")?;
        self.c.extend([
            LocalSet(DATE_REF),
            LocalGet(DAYS),
            I64Const(1),
            I64Sub,
            I64Const(7),
            I64RemS,
            I64Const(1),
            I64Add,
            LocalSet(DAYS),
            Else,
            LocalGet(DAYS),
            I64Const(1),
            I64LtS,
            If(EMPTY),
            LocalGet(DATE_REF),
            LocalGet(DAYS),
            I64Const(7),
        ]);
        self.static_call(MATH, "subtractExact", "(JJ)J")?;
        self.c.extend([I64Const(7), I64DivS]);
        self.plus("WEEKS")?;
        self.c.extend([
            LocalSet(DATE_REF),
            LocalGet(DAYS),
            I64Const(6),
            I64Add,
            I64Const(7),
            I64RemS,
            I64Const(1),
            I64Add,
            LocalSet(DAYS),
            End,
            End,
        ]);
        self.constant(Builtin::ChronoField, DOW);
        self.c.push(LocalGet(DAYS));
        self.call(Builtin::ChronoField, "checkValidValue", "(J)J")?;
        self.c.extend([Drop, Else]);
        if month {
            self.take(MONTH)?;
            self.c.push(LocalSet(M));
        }
        self.take(week)?;
        self.c.extend([
            I32Const(1),
            I32Sub,
            I32Const(7),
            I32Mul,
            I64ExtendI32S,
            LocalSet(WEEKS),
            LocalGet(D),
            If(EMPTY),
        ]);
        self.take(day)?;
        self.c.extend([
            I32Const(1),
            I32Sub,
            I64ExtendI32S,
            LocalGet(WEEKS),
            I64Add,
            LocalSet(WEEKS),
            Else,
        ]);
        self.take(DOW)?;
        self.c
            .extend([I64ExtendI32S, LocalSet(DAYS), End, LocalGet(0), LocalGet(Y)]);
        if month {
            self.c.extend([LocalGet(M), I32Const(1)]);
            self.call(API, "date", YMD)?;
        } else {
            self.c.push(I32Const(1));
            self.call(API, "dateYearDay", YD)?;
        }
        self.c.push(LocalGet(WEEKS));
        self.plus("DAYS")?;
        self.c.extend([
            LocalSet(DATE_REF),
            End,
            LocalGet(D),
            I32Eqz,
            If(EMPTY),
            LocalGet(DATE_REF),
            LocalGet(DAYS),
        ]);
        self.field(DOW)?;
        self.c.extend([
            I64ExtendI32S,
            I64Sub,
            I64Const(7),
            I64Add,
            I64Const(7),
            I64RemS,
        ]);
        self.plus("DAYS")?;
        self.c
            .extend([LocalSet(DATE_REF), End, LocalGet(STRICT), If(EMPTY)]);
        self.field(if month { MONTH } else { YEAR })?;
        self.c
            .extend([LocalGet(if month { M } else { Y }), I32Ne, If(EMPTY)]);
        let msg = if month {
            "Strict mode rejected resolved date as it is in a different month"
        } else {
            "Strict mode rejected resolved date as it is in a different year"
        };
        throw_message(
            Builtin::DateTimeException,
            concat::word(msg, self.l),
            self.l,
            self.c,
        );
        self.c
            .extend([End, End, LocalGet(DATE_REF), Return, End, End]);
        Ok(())
    }
}

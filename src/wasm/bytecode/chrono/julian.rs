//! Julian day numbers are translated through EPOCH_DAY so non-ISO
//! chronologies and application temporal implementations retain control.
use super::week_field::{chrono_field, chrono_unit};
use super::*;
use crate::wasm::{
    archive_runtime::local_date::{MAX_DAY, MIN_DAY},
    bytecode::{
        boxing::Primitive, collections, exceptions, instant::static_call, language,
        zoned_date_time::Class as Zoned,
    },
};
use Builtin::JulianField;
use wasm_encoder::BlockType;

pub(in crate::wasm::bytecode) const CONSTANTS: &[&str] =
    &["JULIAN_DAY", "MODIFIED_JULIAN_DAY", "RATA_DIE"];
pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I64];
const LABEL: u32 = 2;
const LIMITS: u32 = 3;
const OFFSET: u32 = 4;
const RESOLVE: &str = "(Ljava/util/Map;Ljava/time/temporal/TemporalAccessor;Ljava/time/format/ResolverStyle;)Ljava/time/temporal/TemporalAccessor;";

pub(in crate::wasm::bytecode) fn constant<R: Read + Seek>(
    class: u32,
    ordinal: usize,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let (label, offset) = [
        ("JulianDay", 2440588),
        ("ModifiedJulianDay", 40587),
        ("RataDie", 719163),
    ][ordinal];
    word(CONSTANTS[ordinal], l, c);
    c.push(W::I32Const(ordinal as i32));
    word(label, l, c);
    c.extend([
        W::I64Const(MIN_DAY + offset),
        W::I64Const(MIN_DAY + offset),
        W::I64Const(MAX_DAY + offset),
        W::I64Const(MAX_DAY + offset),
        W::StructNew(l.builtin_instance(Builtin::ValueRange)),
        W::I64Const(offset),
        W::StructNew(class),
    ]);
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Values,
    ValueOf,
    Text(bool),
    Base(bool),
    Flag(bool),
    Range(bool),
    Supported,
    Get,
    Adjust,
    Resolve,
}
impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode) fn] class, name, descriptor => Self;
        (JulianField,"values","()[Ljava/time/temporal/JulianFields$Field;") => Self::Values,
        (JulianField,"valueOf","(Ljava/lang/String;)Ljava/time/temporal/JulianFields$Field;") => Self::ValueOf,
        (JulianField,"toString","()Ljava/lang/String;") => Self::Text(false),
        (JulianField,"getDisplayName","(Ljava/util/Locale;)Ljava/lang/String;") => Self::Text(true),
        (JulianField,"getBaseUnit" | "getRangeUnit","()Ljava/time/temporal/TemporalUnit;") => Self::Base(name=="getBaseUnit"),
        (JulianField,"isDateBased" | "isTimeBased","()Z") => Self::Flag(name=="isDateBased"),
        (JulianField,"range",RANGE) => Self::Range(false),
        (JulianField,"isSupportedBy","(Ljava/time/temporal/TemporalAccessor;)Z") => Self::Supported,
        (JulianField,"getFrom",GET_FROM) => Self::Get,
        (JulianField,"rangeRefinedBy","(Ljava/time/temporal/TemporalAccessor;)Ljava/time/temporal/ValueRange;") => Self::Range(true),
        (JulianField,"adjustInto",ADJUST_INTO) => Self::Adjust,
        (JulianField,"resolve",RESOLVE) => Self::Resolve,
    }
    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Values | Self::ValueOf) {
                STATIC
            } else {
                0
            }
    }
    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        use W::*;
        let c = &mut code;
        let mut locals = vec![];
        if matches!(self, Self::Supported | Self::Range(true) | Self::Get) {
            nonnull(1, l, c);
            c.push(LocalGet(1));
            chrono_field(Field::EpochDay, l, c);
            if !matches!(self, Self::Get) {
                c.push(Call(virtual_call(ACCESSOR, "isSupported", FIELD_ARG, l)?));
            }
        }
        match self {
            Self::Values => enums::values(JulianField, l, c)?,
            Self::ValueOf => enums::value_of(JulianField, l, c),
            Self::Text(display) => {
                if display {
                    nonnull(1, l, c);
                }
                field(class, LABEL, 0, c);
            }
            Self::Base(base) => chrono_unit(if base { Unit::Days } else { Unit::Forever }, l, c),
            Self::Flag(date) => c.push(I32Const(i32::from(date))),
            Self::Supported => {}
            Self::Range(refine) => {
                if refine {
                    c.extend([I32Eqz, If(BlockType::Empty)]);
                    word("Unsupported field: ", l, c);
                    field(class, LABEL, 0, c);
                    c.extend([Call(l.concatenate_strings(2)), LocalSet(1)]);
                    exceptions::throw_new_with_message(
                        l.exception(Builtin::DateTimeException),
                        LocalGet(1),
                        c,
                    );
                    c.push(End);
                }
                field(class, LIMITS, 0, c);
            }
            Self::Get => {
                c.push(Call(virtual_call(ACCESSOR, "getLong", GET_LONG, l)?));
                field(class, OFFSET, 0, c);
                c.push(I64Add);
            }
            Self::Adjust => {
                field(class, LIMITS, 0, c);
                c.extend([
                    LocalGet(2),
                    Call(virtual_call(
                        Builtin::ValueRange,
                        "isValidValue",
                        "(J)Z",
                        l,
                    )?),
                    I32Eqz,
                    If(BlockType::Empty),
                ]);
                word("Invalid value: ", l, c);
                field(class, LABEL, 0, c);
                word(" ", l, c);
                c.extend([
                    LocalGet(2),
                    Call(static_call(
                        class,
                        Builtin::String,
                        "valueOf",
                        "(J)Ljava/lang/String;",
                        l,
                    )?),
                    Call(l.concatenate_strings(4)),
                    LocalSet(1),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::DateTimeException),
                    LocalGet(1),
                    c,
                );
                c.push(End);
                nonnull(1, l, c);
                c.push(LocalGet(1));
                chrono_field(Field::EpochDay, l, c);
                c.push(LocalGet(2));
                field(class, OFFSET, 0, c);
                c.extend([I64Sub, Call(virtual_call(TEMPORAL, "with", WITH, l)?)]);
            }
            Self::Resolve => {
                let map = Builtin::Collections(collections::Class::Map);
                let long = Builtin::Wrapper(Primitive::Long);
                let cal = Zoned::Chronology.builtin();
                let lenient = l.object_constant(Zoned::ResolverStyle.builtin(), "LENIENT");
                locals.push(ValType::I64);
                nonnull(1, l, c);
                c.extend([
                    LocalGet(1),
                    LocalGet(0),
                    Call(virtual_call(
                        map,
                        "remove",
                        "(Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                    LocalSet(1),
                ]);
                nonnull(1, l, c);
                c.push(LocalGet(1));
                let ty = l.classes.load_builtin(long);
                l.checked_cast(ty, 1, c);
                c.extend([
                    Call(virtual_call(long, "longValue", "()J", l)?),
                    LocalSet(4),
                    LocalGet(2),
                    Call(static_call(
                        class,
                        cal,
                        "from",
                        "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/chrono/Chronology;",
                        l,
                    )?),
                    Call(l.initialize(lenient.owner)),
                    LocalGet(3),
                    GlobalGet(lenient.index),
                    RefEq,
                    I32Eqz,
                    If(BlockType::Empty),
                ]);
                field(class, LIMITS, 0, c);
                c.extend([
                    LocalGet(4),
                    LocalGet(0),
                    Call(virtual_call(
                        Builtin::ValueRange,
                        "checkValidValue",
                        RANGE_CHECK,
                        l,
                    )?),
                    Drop,
                    End,
                    LocalGet(4),
                ]);
                field(class, OFFSET, 0, c);
                c.extend([
                    Call(static_call(
                        class,
                        Builtin::Language(language::Class::Math),
                        "subtractExact",
                        "(JJ)J",
                        l,
                    )?),
                    Call(virtual_call(
                        cal,
                        "dateEpochDay",
                        "(J)Ljava/time/chrono/ChronoLocalDate;",
                        l,
                    )?),
                ]);
            }
        }
        c.push(End);
        Ok(Body::new(locals, code))
    }
}

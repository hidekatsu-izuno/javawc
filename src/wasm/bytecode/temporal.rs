mod defaults;
pub(super) use defaults::{DefaultMethod, get_int, subtract_unit};

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{MethodRef, PUBLIC};

use super::{
    Body,
    documents::{cast, field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD, TAG},
    link::Linker,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Accessor,
    Temporal,
    Adjuster,
    Amount,
    ChronoPeriod,
    Field,
    Unit,
    Query,
}

impl Class {
    pub const ALL: [Self; 8] = [
        Self::Accessor,
        Self::Temporal,
        Self::Adjuster,
        Self::Amount,
        Self::ChronoPeriod,
        Self::Field,
        Self::Unit,
        Self::Query,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Accessor => "java/time/temporal/TemporalAccessor",
            Self::Temporal => "java/time/temporal/Temporal",
            Self::Adjuster => "java/time/temporal/TemporalAdjuster",
            Self::Amount => "java/time/temporal/TemporalAmount",
            Self::ChronoPeriod => "java/time/chrono/ChronoPeriod",
            Self::Field => "java/time/temporal/TemporalField",
            Self::Unit => "java/time/temporal/TemporalUnit",
            Self::Query => "java/time/temporal/TemporalQuery",
        }
    }

    pub fn methods(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Accessor => &[
                ("isSupported", "(Ljava/time/temporal/TemporalField;)Z"),
                ("get", "(Ljava/time/temporal/TemporalField;)I"),
                ("getLong", "(Ljava/time/temporal/TemporalField;)J"),
                (
                    "range",
                    "(Ljava/time/temporal/TemporalField;)Ljava/time/temporal/ValueRange;",
                ),
                (
                    "query",
                    "(Ljava/time/temporal/TemporalQuery;)Ljava/lang/Object;",
                ),
            ],
            Self::Temporal => &[
                ("isSupported", "(Ljava/time/temporal/TemporalUnit;)Z"),
                (
                    "with",
                    "(Ljava/time/temporal/TemporalAdjuster;)Ljava/time/temporal/Temporal;",
                ),
                (
                    "with",
                    "(Ljava/time/temporal/TemporalField;J)Ljava/time/temporal/Temporal;",
                ),
                (
                    "plus",
                    "(Ljava/time/temporal/TemporalAmount;)Ljava/time/temporal/Temporal;",
                ),
                (
                    "plus",
                    "(JLjava/time/temporal/TemporalUnit;)Ljava/time/temporal/Temporal;",
                ),
                (
                    "minus",
                    "(Ljava/time/temporal/TemporalAmount;)Ljava/time/temporal/Temporal;",
                ),
                (
                    "minus",
                    "(JLjava/time/temporal/TemporalUnit;)Ljava/time/temporal/Temporal;",
                ),
                (
                    "until",
                    "(Ljava/time/temporal/Temporal;Ljava/time/temporal/TemporalUnit;)J",
                ),
            ],
            Self::Adjuster => &[(
                "adjustInto",
                "(Ljava/time/temporal/Temporal;)Ljava/time/temporal/Temporal;",
            )],
            Self::Amount => &[
                ("get", "(Ljava/time/temporal/TemporalUnit;)J"),
                ("getUnits", "()Ljava/util/List;"),
                (
                    "addTo",
                    "(Ljava/time/temporal/Temporal;)Ljava/time/temporal/Temporal;",
                ),
                (
                    "subtractFrom",
                    "(Ljava/time/temporal/Temporal;)Ljava/time/temporal/Temporal;",
                ),
            ],
            Self::ChronoPeriod => &[
                ("get", "(Ljava/time/temporal/TemporalUnit;)J"),
                ("getUnits", "()Ljava/util/List;"),
                ("getChronology", "()Ljava/time/chrono/Chronology;"),
                (
                    "plus",
                    "(Ljava/time/temporal/TemporalAmount;)Ljava/time/chrono/ChronoPeriod;",
                ),
                (
                    "minus",
                    "(Ljava/time/temporal/TemporalAmount;)Ljava/time/chrono/ChronoPeriod;",
                ),
                ("multipliedBy", "(I)Ljava/time/chrono/ChronoPeriod;"),
                ("normalized", "()Ljava/time/chrono/ChronoPeriod;"),
                (
                    "addTo",
                    "(Ljava/time/temporal/Temporal;)Ljava/time/temporal/Temporal;",
                ),
                (
                    "subtractFrom",
                    "(Ljava/time/temporal/Temporal;)Ljava/time/temporal/Temporal;",
                ),
                ("equals", "(Ljava/lang/Object;)Z"),
                ("hashCode", "()I"),
                ("toString", "()Ljava/lang/String;"),
            ],
            Self::Field => &[
                (
                    "resolve",
                    "(Ljava/util/Map;Ljava/time/temporal/TemporalAccessor;Ljava/time/format/ResolverStyle;)Ljava/time/temporal/TemporalAccessor;",
                ),
                ("getDisplayName", "(Ljava/util/Locale;)Ljava/lang/String;"),
                ("toString", "()Ljava/lang/String;"),
                ("getBaseUnit", "()Ljava/time/temporal/TemporalUnit;"),
                ("getRangeUnit", "()Ljava/time/temporal/TemporalUnit;"),
                ("range", "()Ljava/time/temporal/ValueRange;"),
                ("isDateBased", "()Z"),
                ("isTimeBased", "()Z"),
                ("isSupportedBy", "(Ljava/time/temporal/TemporalAccessor;)Z"),
                (
                    "rangeRefinedBy",
                    "(Ljava/time/temporal/TemporalAccessor;)Ljava/time/temporal/ValueRange;",
                ),
                ("getFrom", "(Ljava/time/temporal/TemporalAccessor;)J"),
                (
                    "adjustInto",
                    "(Ljava/time/temporal/Temporal;J)Ljava/time/temporal/Temporal;",
                ),
            ],
            Self::Unit => &[
                ("toString", "()Ljava/lang/String;"),
                ("getDuration", "()Ljava/time/Duration;"),
                ("isDurationEstimated", "()Z"),
                ("isDateBased", "()Z"),
                ("isTimeBased", "()Z"),
                ("isSupportedBy", "(Ljava/time/temporal/Temporal;)Z"),
                (
                    "addTo",
                    "(Ljava/time/temporal/Temporal;J)Ljava/time/temporal/Temporal;",
                ),
                (
                    "between",
                    "(Ljava/time/temporal/Temporal;Ljava/time/temporal/Temporal;)J",
                ),
            ],
            Self::Query => &[(
                "queryFrom",
                "(Ljava/time/temporal/TemporalAccessor;)Ljava/lang/Object;",
            )],
        }
    }
}

pub(super) use super::zoned_date_time::default_query;

pub(super) const PARSED_TEXT: u32 = exceptions::THROWABLE_FIELDS.len() as u32;
pub(super) const ERROR_INDEX: u32 = PARSED_TEXT + 1;
pub(super) const PARSE_FIELDS: &[ValType] = &[PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(super) enum ParseMethod {
    Init(bool),
    Get(u32),
}

impl ParseMethod {
    const OPERATIONS: &[(&str, &str, Self)] = &[
        (
            "<init>",
            "(Ljava/lang/String;Ljava/lang/CharSequence;I)V",
            Self::Init(false),
        ),
        (
            "<init>",
            "(Ljava/lang/String;Ljava/lang/CharSequence;ILjava/lang/Throwable;)V",
            Self::Init(true),
        ),
        (
            "getParsedString",
            "()Ljava/lang/String;",
            Self::Get(PARSED_TEXT),
        ),
        ("getErrorIndex", "()I", Self::Get(ERROR_INDEX)),
    ];

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::OPERATIONS
            .iter()
            .find_map(|&(n, d, method)| ((name, descriptor) == (n, d)).then_some(method))
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::OPERATIONS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn access(self) -> u16 {
        PUBLIC
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        match self {
            Self::Init(has_cause) => {
                let descriptor = if has_cause {
                    "(Ljava/lang/String;Ljava/lang/Throwable;)V"
                } else {
                    "(Ljava/lang/String;)V"
                };
                let parent = linker.classes.load_builtin(Builtin::DateTimeException);
                let constructor = MethodRef {
                    class: Builtin::DateTimeException.name().into(),
                    name: "<init>".into(),
                    descriptor: descriptor.into(),
                };
                let parent = linker
                    .construct(class, &constructor, parent, class)?
                    .expect("DateTimeException constructor");
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                if has_cause {
                    code.push(W::LocalGet(4));
                }
                code.extend([W::Call(parent), W::LocalGet(0), cast(class)]);
                string_from_sequence(2, linker, &mut code)?;
                code.extend([
                    W::StructSet {
                        struct_type_index: class,
                        field_index: PARSED_TEXT,
                    },
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(3),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: ERROR_INDEX,
                    },
                ]);
            }
            Self::Get(index) => field(class, index, 0, &mut code),
        }
        code.push(W::End);
        Ok(Body::new([], code))
    }
}

pub(super) fn string_from_sequence<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(local, linker, code);
    let to_string = virtual_call(Builtin::Object, "toString", "()Ljava/lang/String;", linker)?;
    code.extend([W::LocalGet(local), W::Call(to_string)]);
    Ok(())
}

pub(super) fn throw_parse_error(
    class: u32,
    message: W<'static>,
    text: W<'static>,
    index: W<'static>,
    cause: W<'static>,
    code: &mut Vec<W<'static>>,
) {
    let fields = exceptions::new_throwable(class, cause, message, true);
    code.extend(fields.into_iter().take(PARSED_TEXT as usize));
    code.extend([text, index, W::StructNew(class), W::Throw(TAG)]);
}

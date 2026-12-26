//! Jakarta NoSQL 1.0 public interfaces, annotations and erased descriptors.
//! Providers implement Template and the query interfaces as ordinary CDI beans.
use super::{Class, DefaultValue, DefaultValue::*};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Type {
    AttributeConverter,
    Column,
    Convert,
    DiscriminatorColumn,
    DiscriminatorValue,
    Embeddable,
    Entity,
    Id,
    Inheritance,
    MappedSuperclass,
    MapperDeleteFrom,
    MapperDeleteNameCondition,
    MapperDeleteNotCondition,
    MapperDeleteQueryBuild,
    MapperDeleteWhere,
    MapperFrom,
    MapperLimit,
    MapperNameCondition,
    MapperNameOrder,
    MapperNotCondition,
    MapperOrder,
    MapperQueryBuild,
    MapperSkip,
    MapperWhere,
    QueryMapper,
    Template,
}

pub(super) const TYPES: &[Class] = &[
    Class::NoSql(Type::AttributeConverter),
    Class::NoSql(Type::Column),
    Class::NoSql(Type::Convert),
    Class::NoSql(Type::DiscriminatorColumn),
    Class::NoSql(Type::DiscriminatorValue),
    Class::NoSql(Type::Embeddable),
    Class::NoSql(Type::Entity),
    Class::NoSql(Type::Id),
    Class::NoSql(Type::Inheritance),
    Class::NoSql(Type::MappedSuperclass),
    Class::NoSql(Type::MapperDeleteFrom),
    Class::NoSql(Type::MapperDeleteNameCondition),
    Class::NoSql(Type::MapperDeleteNotCondition),
    Class::NoSql(Type::MapperDeleteQueryBuild),
    Class::NoSql(Type::MapperDeleteWhere),
    Class::NoSql(Type::MapperFrom),
    Class::NoSql(Type::MapperLimit),
    Class::NoSql(Type::MapperNameCondition),
    Class::NoSql(Type::MapperNameOrder),
    Class::NoSql(Type::MapperNotCondition),
    Class::NoSql(Type::MapperOrder),
    Class::NoSql(Type::MapperQueryBuild),
    Class::NoSql(Type::MapperSkip),
    Class::NoSql(Type::MapperWhere),
    Class::NoSql(Type::QueryMapper),
    Class::NoSql(Type::Template),
];

impl Type {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::AttributeConverter => "jakarta/nosql/AttributeConverter",
            Self::Column => "jakarta/nosql/Column",
            Self::Convert => "jakarta/nosql/Convert",
            Self::DiscriminatorColumn => "jakarta/nosql/DiscriminatorColumn",
            Self::DiscriminatorValue => "jakarta/nosql/DiscriminatorValue",
            Self::Embeddable => "jakarta/nosql/Embeddable",
            Self::Entity => "jakarta/nosql/Entity",
            Self::Id => "jakarta/nosql/Id",
            Self::Inheritance => "jakarta/nosql/Inheritance",
            Self::MappedSuperclass => "jakarta/nosql/MappedSuperclass",
            Self::MapperDeleteFrom => "jakarta/nosql/QueryMapper$MapperDeleteFrom",
            Self::MapperDeleteNameCondition => {
                "jakarta/nosql/QueryMapper$MapperDeleteNameCondition"
            }
            Self::MapperDeleteNotCondition => "jakarta/nosql/QueryMapper$MapperDeleteNotCondition",
            Self::MapperDeleteQueryBuild => "jakarta/nosql/QueryMapper$MapperDeleteQueryBuild",
            Self::MapperDeleteWhere => "jakarta/nosql/QueryMapper$MapperDeleteWhere",
            Self::MapperFrom => "jakarta/nosql/QueryMapper$MapperFrom",
            Self::MapperLimit => "jakarta/nosql/QueryMapper$MapperLimit",
            Self::MapperNameCondition => "jakarta/nosql/QueryMapper$MapperNameCondition",
            Self::MapperNameOrder => "jakarta/nosql/QueryMapper$MapperNameOrder",
            Self::MapperNotCondition => "jakarta/nosql/QueryMapper$MapperNotCondition",
            Self::MapperOrder => "jakarta/nosql/QueryMapper$MapperOrder",
            Self::MapperQueryBuild => "jakarta/nosql/QueryMapper$MapperQueryBuild",
            Self::MapperSkip => "jakarta/nosql/QueryMapper$MapperSkip",
            Self::MapperWhere => "jakarta/nosql/QueryMapper$MapperWhere",
            Self::QueryMapper => "jakarta/nosql/QueryMapper",
            Self::Template => "jakarta/nosql/Template",
        }
    }

    pub(in crate::wasm::bytecode) fn parent(self) -> Option<Self> {
        Some(match self {
            Self::MapperDeleteFrom => Self::MapperDeleteQueryBuild,
            Self::MapperDeleteNotCondition => Self::MapperDeleteNameCondition,
            Self::MapperDeleteWhere => Self::MapperDeleteQueryBuild,
            Self::MapperFrom => Self::MapperQueryBuild,
            Self::MapperLimit => Self::MapperQueryBuild,
            Self::MapperNameOrder => Self::MapperQueryBuild,
            Self::MapperNotCondition => Self::MapperNameCondition,
            Self::MapperSkip => Self::MapperQueryBuild,
            Self::MapperWhere => Self::MapperQueryBuild,
            _ => return None,
        })
    }

    pub(in crate::wasm::bytecode) fn targets(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Column | Self::Convert | Self::Id => Some(&["FIELD", "PARAMETER"]),
            Self::Entity
            | Self::Embeddable
            | Self::DiscriminatorColumn
            | Self::DiscriminatorValue
            | Self::Inheritance
            | Self::MappedSuperclass => Some(&["TYPE"]),
            _ => None,
        }
    }

    pub(super) fn elements(self) -> &'static [(&'static str, &'static str, DefaultValue)] {
        match self {
            Self::AttributeConverter => &[
                (
                    "convertToDatabaseColumn",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    Required,
                ),
                (
                    "convertToEntityAttribute",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    Required,
                ),
            ],
            Self::Column => &[
                ("value", "()Ljava/lang/String;", EmptyString),
                ("udt", "()Ljava/lang/String;", EmptyString),
            ],
            Self::Convert => &[("value", "()Ljava/lang/Class;", Required)],
            Self::DiscriminatorColumn => &[("value", "()Ljava/lang/String;", Text("dtype"))],
            Self::DiscriminatorValue => &[("value", "()Ljava/lang/String;", Required)],
            Self::Embeddable => &[(
                "value",
                "()Ljakarta/nosql/Embeddable$EmbeddableType;",
                Enum("Ljakarta/nosql/Embeddable$EmbeddableType;", "FLAT"),
            )],
            Self::Entity => &[("value", "()Ljava/lang/String;", EmptyString)],
            Self::Id => &[("value", "()Ljava/lang/String;", Text("_id"))],
            Self::Inheritance => &[],
            Self::MappedSuperclass => &[],
            Self::MapperDeleteFrom => &[(
                "where",
                "(Ljava/lang/String;)Ljakarta/nosql/QueryMapper$MapperDeleteNameCondition;",
                Required,
            )],
            Self::MapperDeleteNameCondition => &[
                (
                    "eq",
                    "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
                    Required,
                ),
                (
                    "like",
                    "(Ljava/lang/String;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
                    Required,
                ),
                (
                    "gt",
                    "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
                    Required,
                ),
                (
                    "gte",
                    "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
                    Required,
                ),
                (
                    "lt",
                    "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
                    Required,
                ),
                (
                    "lte",
                    "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
                    Required,
                ),
                (
                    "between",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
                    Required,
                ),
                (
                    "in",
                    "(Ljava/lang/Iterable;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
                    Required,
                ),
                (
                    "not",
                    "()Ljakarta/nosql/QueryMapper$MapperDeleteNotCondition;",
                    Required,
                ),
            ],
            Self::MapperDeleteNotCondition => &[],
            Self::MapperDeleteQueryBuild => &[("execute", "()V", Required)],
            Self::MapperDeleteWhere => &[
                (
                    "and",
                    "(Ljava/lang/String;)Ljakarta/nosql/QueryMapper$MapperDeleteNameCondition;",
                    Required,
                ),
                (
                    "or",
                    "(Ljava/lang/String;)Ljakarta/nosql/QueryMapper$MapperDeleteNameCondition;",
                    Required,
                ),
            ],
            Self::MapperFrom => &[
                (
                    "where",
                    "(Ljava/lang/String;)Ljakarta/nosql/QueryMapper$MapperNameCondition;",
                    Required,
                ),
                (
                    "skip",
                    "(J)Ljakarta/nosql/QueryMapper$MapperSkip;",
                    Required,
                ),
                (
                    "limit",
                    "(J)Ljakarta/nosql/QueryMapper$MapperLimit;",
                    Required,
                ),
                (
                    "orderBy",
                    "(Ljava/lang/String;)Ljakarta/nosql/QueryMapper$MapperOrder;",
                    Required,
                ),
            ],
            Self::MapperLimit => &[(
                "skip",
                "(J)Ljakarta/nosql/QueryMapper$MapperSkip;",
                Required,
            )],
            Self::MapperNameCondition => &[
                (
                    "eq",
                    "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperWhere;",
                    Required,
                ),
                (
                    "like",
                    "(Ljava/lang/String;)Ljakarta/nosql/QueryMapper$MapperWhere;",
                    Required,
                ),
                (
                    "gt",
                    "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperWhere;",
                    Required,
                ),
                (
                    "gte",
                    "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperWhere;",
                    Required,
                ),
                (
                    "lt",
                    "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperWhere;",
                    Required,
                ),
                (
                    "lte",
                    "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperWhere;",
                    Required,
                ),
                (
                    "between",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperWhere;",
                    Required,
                ),
                (
                    "in",
                    "(Ljava/lang/Iterable;)Ljakarta/nosql/QueryMapper$MapperWhere;",
                    Required,
                ),
                (
                    "not",
                    "()Ljakarta/nosql/QueryMapper$MapperNotCondition;",
                    Required,
                ),
            ],
            Self::MapperNameOrder => &[
                (
                    "orderBy",
                    "(Ljava/lang/String;)Ljakarta/nosql/QueryMapper$MapperOrder;",
                    Required,
                ),
                (
                    "skip",
                    "(J)Ljakarta/nosql/QueryMapper$MapperSkip;",
                    Required,
                ),
                (
                    "limit",
                    "(J)Ljakarta/nosql/QueryMapper$MapperLimit;",
                    Required,
                ),
            ],
            Self::MapperNotCondition => &[],
            Self::MapperOrder => &[
                (
                    "asc",
                    "()Ljakarta/nosql/QueryMapper$MapperNameOrder;",
                    Required,
                ),
                (
                    "desc",
                    "()Ljakarta/nosql/QueryMapper$MapperNameOrder;",
                    Required,
                ),
            ],
            Self::MapperQueryBuild => &[
                ("result", "()Ljava/util/List;", Required),
                ("stream", "()Ljava/util/stream/Stream;", Required),
                ("singleResult", "()Ljava/util/Optional;", Required),
            ],
            Self::MapperSkip => &[(
                "limit",
                "(J)Ljakarta/nosql/QueryMapper$MapperLimit;",
                Required,
            )],
            Self::MapperWhere => &[
                (
                    "and",
                    "(Ljava/lang/String;)Ljakarta/nosql/QueryMapper$MapperNameCondition;",
                    Required,
                ),
                (
                    "or",
                    "(Ljava/lang/String;)Ljakarta/nosql/QueryMapper$MapperNameCondition;",
                    Required,
                ),
                (
                    "skip",
                    "(J)Ljakarta/nosql/QueryMapper$MapperSkip;",
                    Required,
                ),
                (
                    "limit",
                    "(J)Ljakarta/nosql/QueryMapper$MapperLimit;",
                    Required,
                ),
                (
                    "orderBy",
                    "(Ljava/lang/String;)Ljakarta/nosql/QueryMapper$MapperOrder;",
                    Required,
                ),
            ],
            Self::QueryMapper => &[],
            Self::Template => &[
                ("insert", "(Ljava/lang/Object;)Ljava/lang/Object;", Required),
                (
                    "insert",
                    "(Ljava/lang/Object;Ljava/time/Duration;)Ljava/lang/Object;",
                    Required,
                ),
                (
                    "insert",
                    "(Ljava/lang/Iterable;)Ljava/lang/Iterable;",
                    Required,
                ),
                (
                    "insert",
                    "(Ljava/lang/Iterable;Ljava/time/Duration;)Ljava/lang/Iterable;",
                    Required,
                ),
                ("update", "(Ljava/lang/Object;)Ljava/lang/Object;", Required),
                (
                    "update",
                    "(Ljava/lang/Iterable;)Ljava/lang/Iterable;",
                    Required,
                ),
                (
                    "find",
                    "(Ljava/lang/Class;Ljava/lang/Object;)Ljava/util/Optional;",
                    Required,
                ),
                ("delete", "(Ljava/lang/Class;Ljava/lang/Object;)V", Required),
                (
                    "select",
                    "(Ljava/lang/Class;)Ljakarta/nosql/QueryMapper$MapperFrom;",
                    Required,
                ),
                (
                    "delete",
                    "(Ljava/lang/Class;)Ljakarta/nosql/QueryMapper$MapperDeleteFrom;",
                    Required,
                ),
            ],
        }
    }
}

pub(in crate::wasm::bytecode) fn signature(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static str> {
    Some(match (owner, name, descriptor) {
        (
            "AttributeConverter",
            "convertToDatabaseColumn",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
        ) => "(TX;)TY;",
        (
            "AttributeConverter",
            "convertToEntityAttribute",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
        ) => "(TY;)TX;",
        ("Convert", "value", "()Ljava/lang/Class;") => {
            "()Ljava/lang/Class<+Ljakarta/nosql/AttributeConverter<**>;>;"
        }
        (
            "QueryMapper$MapperDeleteNameCondition",
            "eq",
            "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
        ) => "<T:Ljava/lang/Object;>(TT;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
        (
            "QueryMapper$MapperDeleteNameCondition",
            "gt",
            "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
        ) => "<T:Ljava/lang/Object;>(TT;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
        (
            "QueryMapper$MapperDeleteNameCondition",
            "gte",
            "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
        ) => "<T:Ljava/lang/Object;>(TT;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
        (
            "QueryMapper$MapperDeleteNameCondition",
            "lt",
            "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
        ) => "<T:Ljava/lang/Object;>(TT;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
        (
            "QueryMapper$MapperDeleteNameCondition",
            "lte",
            "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
        ) => "<T:Ljava/lang/Object;>(TT;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
        (
            "QueryMapper$MapperDeleteNameCondition",
            "between",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
        ) => "<T:Ljava/lang/Object;>(TT;TT;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
        (
            "QueryMapper$MapperDeleteNameCondition",
            "in",
            "(Ljava/lang/Iterable;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;",
        ) => {
            "<T:Ljava/lang/Object;>(Ljava/lang/Iterable<TT;>;)Ljakarta/nosql/QueryMapper$MapperDeleteWhere;"
        }
        (
            "QueryMapper$MapperNameCondition",
            "eq",
            "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperWhere;",
        ) => "<T:Ljava/lang/Object;>(TT;)Ljakarta/nosql/QueryMapper$MapperWhere;",
        (
            "QueryMapper$MapperNameCondition",
            "gt",
            "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperWhere;",
        ) => "<T:Ljava/lang/Object;>(TT;)Ljakarta/nosql/QueryMapper$MapperWhere;",
        (
            "QueryMapper$MapperNameCondition",
            "gte",
            "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperWhere;",
        ) => "<T:Ljava/lang/Object;>(TT;)Ljakarta/nosql/QueryMapper$MapperWhere;",
        (
            "QueryMapper$MapperNameCondition",
            "lt",
            "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperWhere;",
        ) => "<T:Ljava/lang/Object;>(TT;)Ljakarta/nosql/QueryMapper$MapperWhere;",
        (
            "QueryMapper$MapperNameCondition",
            "lte",
            "(Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperWhere;",
        ) => "<T:Ljava/lang/Object;>(TT;)Ljakarta/nosql/QueryMapper$MapperWhere;",
        (
            "QueryMapper$MapperNameCondition",
            "between",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljakarta/nosql/QueryMapper$MapperWhere;",
        ) => "<T:Ljava/lang/Object;>(TT;TT;)Ljakarta/nosql/QueryMapper$MapperWhere;",
        (
            "QueryMapper$MapperNameCondition",
            "in",
            "(Ljava/lang/Iterable;)Ljakarta/nosql/QueryMapper$MapperWhere;",
        ) => {
            "<T:Ljava/lang/Object;>(Ljava/lang/Iterable<TT;>;)Ljakarta/nosql/QueryMapper$MapperWhere;"
        }
        ("QueryMapper$MapperQueryBuild", "result", "()Ljava/util/List;") => {
            "<T:Ljava/lang/Object;>()Ljava/util/List<TT;>;"
        }
        ("QueryMapper$MapperQueryBuild", "stream", "()Ljava/util/stream/Stream;") => {
            "<T:Ljava/lang/Object;>()Ljava/util/stream/Stream<TT;>;"
        }
        ("QueryMapper$MapperQueryBuild", "singleResult", "()Ljava/util/Optional;") => {
            "<T:Ljava/lang/Object;>()Ljava/util/Optional<TT;>;"
        }
        ("Template", "insert", "(Ljava/lang/Object;)Ljava/lang/Object;") => {
            "<T:Ljava/lang/Object;>(TT;)TT;"
        }
        ("Template", "insert", "(Ljava/lang/Object;Ljava/time/Duration;)Ljava/lang/Object;") => {
            "<T:Ljava/lang/Object;>(TT;Ljava/time/Duration;)TT;"
        }
        ("Template", "insert", "(Ljava/lang/Iterable;)Ljava/lang/Iterable;") => {
            "<T:Ljava/lang/Object;>(Ljava/lang/Iterable<TT;>;)Ljava/lang/Iterable<TT;>;"
        }
        (
            "Template",
            "insert",
            "(Ljava/lang/Iterable;Ljava/time/Duration;)Ljava/lang/Iterable;",
        ) => {
            "<T:Ljava/lang/Object;>(Ljava/lang/Iterable<TT;>;Ljava/time/Duration;)Ljava/lang/Iterable<TT;>;"
        }
        ("Template", "update", "(Ljava/lang/Object;)Ljava/lang/Object;") => {
            "<T:Ljava/lang/Object;>(TT;)TT;"
        }
        ("Template", "update", "(Ljava/lang/Iterable;)Ljava/lang/Iterable;") => {
            "<T:Ljava/lang/Object;>(Ljava/lang/Iterable<TT;>;)Ljava/lang/Iterable<TT;>;"
        }
        ("Template", "find", "(Ljava/lang/Class;Ljava/lang/Object;)Ljava/util/Optional;") => {
            "<T:Ljava/lang/Object;K:Ljava/lang/Object;>(Ljava/lang/Class<TT;>;TK;)Ljava/util/Optional<TT;>;"
        }
        ("Template", "delete", "(Ljava/lang/Class;Ljava/lang/Object;)V") => {
            "<T:Ljava/lang/Object;K:Ljava/lang/Object;>(Ljava/lang/Class<TT;>;TK;)V"
        }
        ("Template", "select", "(Ljava/lang/Class;)Ljakarta/nosql/QueryMapper$MapperFrom;") => {
            "<T:Ljava/lang/Object;>(Ljava/lang/Class<TT;>;)Ljakarta/nosql/QueryMapper$MapperFrom;"
        }
        (
            "Template",
            "delete",
            "(Ljava/lang/Class;)Ljakarta/nosql/QueryMapper$MapperDeleteFrom;",
        ) => {
            "<T:Ljava/lang/Object;>(Ljava/lang/Class<TT;>;)Ljakarta/nosql/QueryMapper$MapperDeleteFrom;"
        }
        _ => return None,
    })
}

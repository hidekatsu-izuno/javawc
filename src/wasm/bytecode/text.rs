//! Java text formatting types and their WasmGC storage.

mod attributed;
pub(super) mod text_attribute;
mod attributed_string;
mod bidi;
mod boundaries;
pub(super) use boundaries::locales_array;
mod character_iterator;
mod choice;
mod collator;
pub(super) mod date_format;
mod date_symbols;
mod decimal_format;
mod decimal_symbols;
mod list;
mod format_identity;
pub(super) mod message;
mod normalization;
mod position;
pub(super) mod regular;
pub(super) mod spi;
mod util_spi;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, MethodRef, PROTECTED, PUBLIC, STATIC};
use crate::wasm::archive_runtime::Import;

use super::{
    Body, concat,
    documents::{nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD, TAG},
    link::{Linker, NULL_REF},
    standard,
};

const EXTERN: ValType = ValType::Ref(RefType::EXTERNREF);
const FORMAT_BUFFER: &str =
    "(Ljava/lang/Object;Ljava/lang/StringBuffer;Ljava/text/FieldPosition;)Ljava/lang/StringBuffer;";
const OBJECT_STRING: &str = "(Ljava/lang/Object;)Ljava/lang/String;";
const PARSE_OBJECT: &str = "(Ljava/lang/String;Ljava/text/ParsePosition;)Ljava/lang/Object;";
const PARSE_ARRAY: &str = "(Ljava/lang/String;Ljava/text/ParsePosition;)[Ljava/lang/Object;";
const LOCALE: &str = "()Ljava/util/Locale;";
const STRING: &str = "()Ljava/lang/String;";
const ERROR_OFFSET: u32 = exceptions::THROWABLE_FIELDS.len() as u32;
const ATTRIBUTE_FIELD: u32 = 3;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    LocaleServiceProvider,
    CalendarDataProvider,
    CalendarNameProvider,
    CurrencyNameProvider,
    LocaleNameProvider,
    TimeZoneNameProvider,
    ToolProvider,
    BreakIteratorProvider,
    CollatorProvider,
    DateFormatProvider,
    DateFormatSymbolsProvider,
    DecimalFormatSymbolsProvider,
    NumberFormatProvider,
    BreakIterator,
    RuleBreakIterator,
    DictionaryBreakIterator,
    GraphemeBreakIterator,
    CharacterIterator,
    StringCharacterIterator,
    SafeCharacterIterator,
    CharArrayIterator,
    Collator,
    CollationElementIterator,
    RuleBasedCollator,
    CollationKey,
    RuleBasedCollationKey,
    RegexPattern,
    RegexPredicate,
    RegexIterator,
    RegexMatcher,
    MatchResult,
    ImmutableMatchResult,
    Format,
    MessageFormat,
    DateFormat,
    SimpleDateFormat,
    DateSymbols,
    NumberFormat,
    DecimalFormat,
    DecimalSymbols,
    FieldPosition,
    ParsePosition,
    ParseException,
    TextAttribute,
    CharacterAttribute,
    FormatField,
    MessageField,
    NumberField,
    NumberStyle,
    Bidi,
    Normalizer,
    NormalizerForm,
    Annotation,
    CompactNumberFormat,
    ChoiceFormat,
    ListType,
    ListStyle,
    ListFormat,
    ClassicFormat,
    AttributedIterator,
    AttributedString,
    StringCursor,
    AttributeCursor,
    DateField,
    Collector,
}

use Class::*;

impl Class {
    pub const ALL: &'static [Self] = &[
        LocaleServiceProvider,
        CalendarDataProvider,
        CalendarNameProvider,
        CurrencyNameProvider,
        LocaleNameProvider,
        TimeZoneNameProvider,
        ToolProvider,
        BreakIteratorProvider,
        CollatorProvider,
        DateFormatProvider,
        DateFormatSymbolsProvider,
        DecimalFormatSymbolsProvider,
        NumberFormatProvider,
        BreakIterator,
        RuleBreakIterator,
        DictionaryBreakIterator,
        GraphemeBreakIterator,
        CharacterIterator,
        StringCharacterIterator,
        SafeCharacterIterator,
        CharArrayIterator,
        Collator,
        CollationElementIterator,
        RuleBasedCollator,
        CollationKey,
        RuleBasedCollationKey,
        RegexPattern,
        RegexPredicate,
        RegexIterator,
        RegexMatcher,
        MatchResult,
        ImmutableMatchResult,
        Format,
        MessageFormat,
        DateFormat,
        SimpleDateFormat,
        DateSymbols,
        NumberFormat,
        DecimalFormat,
        DecimalSymbols,
        FieldPosition,
        ParsePosition,
        ParseException,
        TextAttribute,
        CharacterAttribute,
        FormatField,
        MessageField,
        NumberField,
        NumberStyle,
        Bidi,
        Normalizer,
        NormalizerForm,
        Annotation,
        CompactNumberFormat,
        ChoiceFormat,
        ListType,
        ListStyle,
        ListFormat,
        ClassicFormat,
        AttributedIterator,
        AttributedString,
        StringCursor,
        AttributeCursor,
        DateField,
        Collector,
    ];

    pub(self) fn builtin(self) -> Builtin {
        Builtin::Text(self)
    }

    pub fn name(self) -> &'static str {
        match self {
            LocaleServiceProvider => "java/util/spi/LocaleServiceProvider",
            CalendarDataProvider => "java/util/spi/CalendarDataProvider",
            CalendarNameProvider => "java/util/spi/CalendarNameProvider",
            CurrencyNameProvider => "java/util/spi/CurrencyNameProvider",
            LocaleNameProvider => "java/util/spi/LocaleNameProvider",
            TimeZoneNameProvider => "java/util/spi/TimeZoneNameProvider",
            ToolProvider => "java/util/spi/ToolProvider",
            BreakIteratorProvider => "java/text/spi/BreakIteratorProvider",
            CollatorProvider => "java/text/spi/CollatorProvider",
            DateFormatProvider => "java/text/spi/DateFormatProvider",
            DateFormatSymbolsProvider => "java/text/spi/DateFormatSymbolsProvider",
            DecimalFormatSymbolsProvider => "java/text/spi/DecimalFormatSymbolsProvider",
            NumberFormatProvider => "java/text/spi/NumberFormatProvider",
            BreakIterator => "java/text/BreakIterator",
            RuleBreakIterator => "sun/text/RuleBasedBreakIterator",
            DictionaryBreakIterator => "sun/text/DictionaryBasedBreakIterator",
            GraphemeBreakIterator => {
                "sun/util/locale/provider/BreakIteratorProviderImpl$GraphemeBreakIterator"
            }
            CharacterIterator => "java/text/CharacterIterator",
            CharArrayIterator => "java/awt/font/CharArrayIterator",
            SafeCharacterIterator => "sun/text/RuleBasedBreakIterator$SafeCharIterator",
            StringCharacterIterator => "java/text/StringCharacterIterator",
            Collator => "java/text/Collator",
            CollationElementIterator => "java/text/CollationElementIterator",
            RuleBasedCollator => "java/text/RuleBasedCollator",
            CollationKey => "java/text/CollationKey",
            RuleBasedCollationKey => "java/text/RuleBasedCollationKey",
            RegexPattern => "java/util/regex/Pattern",
            RegexPredicate => "javawc/internal/RegexPredicate",
            RegexIterator => "javawc/internal/RegexIterator",
            RegexMatcher => "java/util/regex/Matcher",
            MatchResult => "java/util/regex/MatchResult",
            ImmutableMatchResult => "java/util/regex/Matcher$ImmutableMatchResult",
            Format => "java/text/Format",
            MessageFormat => "java/text/MessageFormat",
            DateFormat => "java/text/DateFormat",
            SimpleDateFormat => "java/text/SimpleDateFormat",
            DateSymbols => "java/text/DateFormatSymbols",
            NumberFormat => "java/text/NumberFormat",
            DecimalFormat => "java/text/DecimalFormat",
            DecimalSymbols => "java/text/DecimalFormatSymbols",
            FieldPosition => "java/text/FieldPosition",
            Collector => "java/text/DontCareFieldPosition",
            ParsePosition => "java/text/ParsePosition",
            ParseException => "java/text/ParseException",
            TextAttribute => "java/awt/font/TextAttribute",
            CharacterAttribute => "java/text/AttributedCharacterIterator$Attribute",
            FormatField => "java/text/Format$Field",
            MessageField => "java/text/MessageFormat$Field",
            NumberField => "java/text/NumberFormat$Field",
            DateField => "java/text/DateFormat$Field",
            NumberStyle => "java/text/NumberFormat$Style",
            Bidi => "java/text/Bidi",
            Normalizer => "java/text/Normalizer",
            NormalizerForm => "java/text/Normalizer$Form",
            Annotation => "java/text/Annotation",
            CompactNumberFormat => "java/text/CompactNumberFormat",
            ChoiceFormat => "java/text/ChoiceFormat",
            ListStyle => "java/text/ListFormat$Style",
            ListType => "java/text/ListFormat$Type",
            ListFormat => "java/text/ListFormat",
            ClassicFormat => "java/time/format/DateTimeFormatter$ClassicFormat",
            AttributedIterator => "java/text/AttributedCharacterIterator",
            AttributedString => "java/text/AttributedString",
            StringCursor => "java/text/AttributedString$StringCursor",
            AttributeCursor => "java/text/AttributedString$AttributedStringIterator",
        }
    }

    pub fn access(self) -> u16 {
        match self {
            LocaleServiceProvider
            | BreakIteratorProvider
            | CalendarDataProvider
            | CalendarNameProvider
            | CurrencyNameProvider
            | LocaleNameProvider
            | TimeZoneNameProvider
            | CollatorProvider
            | DateFormatProvider
            | DateFormatSymbolsProvider
            | DecimalFormatSymbolsProvider
            | NumberFormatProvider => PUBLIC | ABSTRACT,
            Format | DateFormat | NumberFormat | BreakIterator | Collator | CollationKey => {
                PUBLIC | ABSTRACT
            }
            ToolProvider | CharacterIterator | AttributedIterator | MatchResult => PUBLIC | ABSTRACT | INTERFACE,
            ListStyle | ListType | NumberStyle | NormalizerForm => PUBLIC | FINAL | crate::java::classfile::ENUM,
            TextAttribute | Bidi | Normalizer | CollationElementIterator => PUBLIC | FINAL,
            StringCharacterIterator | RegexPattern | RegexMatcher | CompactNumberFormat | ListFormat => {
                PUBLIC | FINAL
            }
            CharArrayIterator => 0,
            Collector
            | StringCursor
            | AttributeCursor
            | ClassicFormat
            | SafeCharacterIterator
            | GraphemeBreakIterator
            | ImmutableMatchResult
            | RuleBasedCollationKey
            | RegexIterator
            | RegexPredicate => FINAL,
            _ => PUBLIC,
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            BreakIteratorProvider
            | CalendarDataProvider
            | CalendarNameProvider
            | CurrencyNameProvider
            | LocaleNameProvider
            | TimeZoneNameProvider
            | CollatorProvider
            | DateFormatProvider
            | DateFormatSymbolsProvider
            | DecimalFormatSymbolsProvider
            | NumberFormatProvider => LocaleServiceProvider.builtin(),
            RuleBreakIterator | GraphemeBreakIterator => BreakIterator.builtin(),
            DictionaryBreakIterator => RuleBreakIterator.builtin(),
            RuleBasedCollator => Collator.builtin(),
            RuleBasedCollationKey => CollationKey.builtin(),
            MessageFormat | DateFormat | NumberFormat | ListFormat | ClassicFormat => Format.builtin(),
            SimpleDateFormat => DateFormat.builtin(),
            Collector => FieldPosition.builtin(),
            DecimalFormat | CompactNumberFormat | ChoiceFormat => NumberFormat.builtin(),
            ListStyle | ListType | NumberStyle | NormalizerForm => Builtin::Enum,
            ParseException => Builtin::Exception,
            TextAttribute | FormatField => CharacterAttribute.builtin(),
            MessageField | NumberField | DateField => FormatField.builtin(),
            _ => Builtin::Object,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            LocaleServiceProvider
            | BreakIteratorProvider
            | CalendarDataProvider
            | CalendarNameProvider
            | CurrencyNameProvider
            | LocaleNameProvider
            | TimeZoneNameProvider
            | CollatorProvider
            | DateFormatProvider
            | DateFormatSymbolsProvider
            | DecimalFormatSymbolsProvider
            | NumberFormatProvider => &[],
            ToolProvider | BreakIterator | CharacterIterator | DictionaryBreakIterator => &[],
            RuleBreakIterator | GraphemeBreakIterator => boundaries::FIELDS,
            StringCharacterIterator => character_iterator::FIELDS,
            SafeCharacterIterator | CharArrayIterator => character_iterator::SAFE_FIELDS,
            Collator => collator::COLLATOR_FIELDS,
            CollationElementIterator => &[PAYLOAD, EXTERN, PAYLOAD],
            RuleBasedCollator => &[EXTERN, PAYLOAD],
            CollationKey | RuleBasedCollationKey => &[PAYLOAD],
            RegexPattern => regular::PATTERN_FIELDS,
            RegexPredicate => &[PAYLOAD, ValType::I32],
            RegexIterator => regular::ITERATOR_FIELDS,
            RegexMatcher => regular::MATCHER_FIELDS,
            ImmutableMatchResult => regular::SNAPSHOT_FIELDS,
            MatchResult => &[],
            Format => &[],
            MessageFormat => message::FIELDS,
            DateFormat => date_format::DATE_FIELDS,
            Collector => &[EXTERN],
            NumberFormat => &[ValType::I32, EXTERN],
            SimpleDateFormat => date_format::FIELDS,
            DateSymbols => date_symbols::FIELDS,
            DecimalSymbols => decimal_symbols::FIELDS,
            DecimalFormat | CompactNumberFormat => decimal_format::FIELDS,
            ChoiceFormat | AttributedIterator => &[],
            AttributedString => &[PAYLOAD, PAYLOAD],
            StringCursor => &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32, PAYLOAD],
            AttributeCursor => &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32, EXTERN],
            ListFormat | ClassicFormat => &[PAYLOAD, EXTERN],
            Bidi => &[EXTERN],
            ListStyle | ListType | NumberStyle | Normalizer | NormalizerForm => &[],
            Annotation => &[PAYLOAD],
            FieldPosition => &[ValType::I32, ValType::I32, ValType::I32, PAYLOAD],
            ParsePosition => &[ValType::I32; 2],
            ParseException => &[ValType::I32],
            CharacterAttribute => &[PAYLOAD],
            TextAttribute | FormatField | MessageField => &[],
            NumberField | DateField => &[ValType::I32],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract,
    FormatInit,
    Normalize(bool),
    Forms(Class, bool),
    ListFactory(bool),
    DescribeFormat(Class),
    MessageIdentity(bool),
    ChoiceStrict,
    ListCustom,
    ListLocale,
    ListEquals,
    ListHash,
    ListIterator,
    ListPatterns,
    FormatList,
    AnnotationInit,
    AnnotationValue,
    AnnotationText,
    Available(Class),
    SupportsLocale,
    ProviderNull(u32),
    CurrencyDisplay,
    ToolName,
    ToolDescription,
    ToolFind,
    ToolRun(bool),
    CompactProvider,
    FormatOne,
    Clone,
    CloneMessage,
    CalendarField,
    Attributed(attributed::Method),
    AttributedStringOp(attributed_string::Method),
    CloneDate,
    Adapter(bool),
    BidiOp(bidi::Method),
    Choice(choice::Method),
    ParseObject,
    ParseObjectAlias,
    Init(bool),
    StaticFormat,
    FormatInto(bool),
    Apply,
    Pattern,
    Locale(bool),
    Slots(message::slots::Method),
    Parse(bool),
    PositionInit(bool),
    AttributePosition(bool),
    GetAttribute,
    PositionField(u32, bool),
    PositionEquals(bool),
    PositionHash(bool),
    PositionText(bool),
    ExceptionInit,
    AttributeInit,
    AttributeName,
    ResolveTextAttribute,
    ResolveFormatField(Class),
    AttributeEquals,
    AttributeHash,
    DateFieldInit,
    CalendarLookup,
    AttributeString,
    Boundary(boundaries::Method),
    CharacterIterator(character_iterator::Method),
    Collator(collator::Method),
    Regex(regular::Method),
    Date(date_format::Method),
    DateSymbols(date_symbols::Method),
    DecimalSymbols(decimal_symbols::Method),
    Decimal(decimal_format::Method),
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Normalizer, "normalize", "(Ljava/lang/CharSequence;Ljava/text/Normalizer$Form;)Ljava/lang/String;") => Self::Normalize(false),
        (Normalizer, "isNormalized", "(Ljava/lang/CharSequence;Ljava/text/Normalizer$Form;)Z") => Self::Normalize(true),
        (ListType, "values", "()[Ljava/text/ListFormat$Type;") => Self::Forms(class, true),
        (ListType, "valueOf", "(Ljava/lang/String;)Ljava/text/ListFormat$Type;") => Self::Forms(class, false),
        (ListStyle, "values", "()[Ljava/text/ListFormat$Style;") => Self::Forms(class, true),
        (ListStyle, "valueOf", "(Ljava/lang/String;)Ljava/text/ListFormat$Style;") => Self::Forms(class, false),
        (ListFormat, "getInstance", "()Ljava/text/ListFormat;") => Self::ListFactory(true),
        (ListFormat, "getInstance", "(Ljava/util/Locale;Ljava/text/ListFormat$Type;Ljava/text/ListFormat$Style;)Ljava/text/ListFormat;") => Self::ListFactory(false),
        (ListFormat, "getInstance", "([Ljava/lang/String;)Ljava/text/ListFormat;") => Self::ListCustom,
        (ListFormat | ChoiceFormat | MessageFormat, "toString", STRING) => Self::DescribeFormat(class),
        (MessageFormat, "equals", "(Ljava/lang/Object;)Z") => Self::MessageIdentity(false),
        (MessageFormat, "hashCode", "()I") => Self::MessageIdentity(true),
        (ChoiceFormat, "isStrict", "()Z") => Self::ChoiceStrict,
        (ChoiceFormat, "setStrict", "(Z)V") => Self::ChoiceStrict,
        (ListFormat, "equals", "(Ljava/lang/Object;)Z") => Self::ListEquals,
        (ListFormat, "hashCode", "()I") => Self::ListHash,
        (ListFormat, "formatToCharacterIterator", "(Ljava/lang/Object;)Ljava/text/AttributedCharacterIterator;") => Self::ListIterator,
        (ListFormat, "getLocale", LOCALE) => Self::ListLocale,
        (ListFormat, "getPatterns", "()[Ljava/lang/String;") => Self::ListPatterns,
        (ListFormat, "format", "(Ljava/util/List;)Ljava/lang/String;") => Self::FormatList,
        (ListFormat, "parse", "(Ljava/lang/String;)Ljava/util/List;") => Self::ParseObject,
        (NormalizerForm, "values", "()[Ljava/text/Normalizer$Form;") => Self::Forms(class, true),
        (NormalizerForm, "valueOf", "(Ljava/lang/String;)Ljava/text/Normalizer$Form;") => Self::Forms(class, false),
        (Annotation, "<init>", "(Ljava/lang/Object;)V") => Self::AnnotationInit,
        (Annotation, "getValue", "()Ljava/lang/Object;") => Self::AnnotationValue,
        (Annotation, "toString", STRING) => Self::AnnotationText,
        (LocaleServiceProvider | BreakIteratorProvider | CollatorProvider | DateFormatProvider | DateFormatSymbolsProvider | DecimalFormatSymbolsProvider | NumberFormatProvider, "<init>", "()V") => Self::FormatInit,
        (NumberFormat, "getAvailableLocales", "()[Ljava/util/Locale;") => Self::Available(NumberFormatProvider),
        (DateFormat | ListFormat, "getAvailableLocales", "()[Ljava/util/Locale;") => Self::Available(DateFormatProvider),
        (DateSymbols, "getAvailableLocales", "()[Ljava/util/Locale;") => Self::Available(DateFormatSymbolsProvider),
        (DecimalSymbols, "getAvailableLocales", "()[Ljava/util/Locale;") => Self::Available(DecimalFormatSymbolsProvider),
        (CalendarDataProvider | CalendarNameProvider | CurrencyNameProvider | LocaleNameProvider | TimeZoneNameProvider, "<init>", "()V") => Self::FormatInit,
        (CalendarDataProvider, "getFirstDayOfWeek" | "getMinimalDaysInFirstWeek", "(Ljava/util/Locale;)I") => Self::Abstract,
        (CalendarNameProvider, "getDisplayName", "(Ljava/lang/String;IIILjava/util/Locale;)Ljava/lang/String;") => Self::Abstract,
        (CalendarNameProvider, "getDisplayNames", "(Ljava/lang/String;IILjava/util/Locale;)Ljava/util/Map;") => Self::Abstract,
        (CurrencyNameProvider, "getSymbol", "(Ljava/lang/String;Ljava/util/Locale;)Ljava/lang/String;") => Self::Abstract,
        (CurrencyNameProvider, "getDisplayName", "(Ljava/lang/String;Ljava/util/Locale;)Ljava/lang/String;") => Self::CurrencyDisplay,
        (LocaleNameProvider, "getDisplayCountry" | "getDisplayLanguage" | "getDisplayVariant", "(Ljava/lang/String;Ljava/util/Locale;)Ljava/lang/String;") => Self::Abstract,
        (LocaleNameProvider, "getDisplayScript", "(Ljava/lang/String;Ljava/util/Locale;)Ljava/lang/String;") => Self::ProviderNull(0),
        (LocaleNameProvider, "getDisplayUnicodeExtensionKey", "(Ljava/lang/String;Ljava/util/Locale;)Ljava/lang/String;") => Self::ProviderNull(2),
        (LocaleNameProvider, "getDisplayUnicodeExtensionType", "(Ljava/lang/String;Ljava/lang/String;Ljava/util/Locale;)Ljava/lang/String;") => Self::ProviderNull(3),
        (TimeZoneNameProvider, "getDisplayName", "(Ljava/lang/String;ZILjava/util/Locale;)Ljava/lang/String;") => Self::Abstract,
        (TimeZoneNameProvider, "getGenericDisplayName", "(Ljava/lang/String;ILjava/util/Locale;)Ljava/lang/String;") => Self::ProviderNull(0),
        (ToolProvider, "name", STRING) => Self::ToolName,
        (ToolProvider, "description", "()Ljava/util/Optional;") => Self::ToolDescription,
        (ToolProvider, "findFirst", "(Ljava/lang/String;)Ljava/util/Optional;") => Self::ToolFind,
        (ToolProvider, "run", "(Ljava/io/PrintWriter;Ljava/io/PrintWriter;[Ljava/lang/String;)I") => Self::ToolRun(false),
        (ToolProvider, "run", "(Ljava/io/PrintStream;Ljava/io/PrintStream;[Ljava/lang/String;)I") => Self::ToolRun(true),
        (LocaleServiceProvider, "getAvailableLocales", "()[Ljava/util/Locale;") => Self::Abstract,
        (LocaleServiceProvider, "isSupportedLocale", "(Ljava/util/Locale;)Z") => Self::SupportsLocale,
        (BreakIteratorProvider, "getCharacterInstance" | "getWordInstance" | "getLineInstance" | "getSentenceInstance", "(Ljava/util/Locale;)Ljava/text/BreakIterator;") => Self::Abstract,
        (CollatorProvider, "getInstance", "(Ljava/util/Locale;)Ljava/text/Collator;") => Self::Abstract,
        (DateFormatProvider, "getDateInstance" | "getTimeInstance", "(ILjava/util/Locale;)Ljava/text/DateFormat;") => Self::Abstract,
        (DateFormatProvider, "getDateTimeInstance", "(IILjava/util/Locale;)Ljava/text/DateFormat;") => Self::Abstract,
        (DateFormatSymbolsProvider, "getInstance", "(Ljava/util/Locale;)Ljava/text/DateFormatSymbols;") => Self::Abstract,
        (DecimalFormatSymbolsProvider, "getInstance", "(Ljava/util/Locale;)Ljava/text/DecimalFormatSymbols;") => Self::Abstract,
        (NumberFormatProvider, "getCurrencyInstance" | "getIntegerInstance" | "getNumberInstance" | "getPercentInstance", "(Ljava/util/Locale;)Ljava/text/NumberFormat;") => Self::Abstract,
        (NumberFormatProvider, "getCompactNumberInstance", "(Ljava/util/Locale;Ljava/text/NumberFormat$Style;)Ljava/text/NumberFormat;") => Self::CompactProvider,
        (Format, "<init>", "()V") => Self::FormatInit,
        (Format, "format", OBJECT_STRING) => Self::FormatOne,
        (Format, "format", FORMAT_BUFFER) => Self::Abstract,
        (Format, "parseObject", PARSE_OBJECT) => Self::Abstract,
        (Format, "parseObject", "(Ljava/lang/String;)Ljava/lang/Object;") => Self::ParseObject,
        (Format | ChoiceFormat, "clone", "()Ljava/lang/Object;") => Self::Clone,
        (MessageFormat, "<init>", "(Ljava/lang/String;)V" | "(Ljava/lang/String;Ljava/util/Locale;)V") => Self::Init(descriptor != "(Ljava/lang/String;)V"),
        (MessageFormat, "format", "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;") => Self::StaticFormat,
        (MessageFormat, "format", "([Ljava/lang/Object;Ljava/lang/StringBuffer;Ljava/text/FieldPosition;)Ljava/lang/StringBuffer;" | FORMAT_BUFFER) => Self::FormatInto(descriptor == FORMAT_BUFFER),
        (ListFormat | ClassicFormat, "format", FORMAT_BUFFER) => Self::Adapter(false),
        (ListFormat | ClassicFormat, "parseObject", PARSE_OBJECT) => Self::Adapter(true),
        (DateFormat | SimpleDateFormat, "clone", "()Ljava/lang/Object;") => Self::CloneDate,
        (MessageFormat, "clone", "()Ljava/lang/Object;") => Self::CloneMessage,
        (MessageFormat, "applyPattern", "(Ljava/lang/String;)V") => Self::Apply,
        (MessageFormat, "toPattern", STRING) => Self::Pattern,
        (MessageFormat, "getFormats", "()[Ljava/text/Format;") => Self::Slots(message::slots::Method::Get(false)),
        (MessageFormat, "getFormatsByArgumentIndex", "()[Ljava/text/Format;") => Self::Slots(message::slots::Method::Get(true)),
        (MessageFormat, "setFormat", "(ILjava/text/Format;)V") => Self::Slots(message::slots::Method::One(false)),
        (MessageFormat, "setFormatByArgumentIndex", "(ILjava/text/Format;)V") => Self::Slots(message::slots::Method::One(true)),
        (MessageFormat, "setFormats", "([Ljava/text/Format;)V") => Self::Slots(message::slots::Method::Many(false)),
        (MessageFormat, "setFormatsByArgumentIndex", "([Ljava/text/Format;)V") => Self::Slots(message::slots::Method::Many(true)),
        (MessageFormat, "getLocale", LOCALE) => Self::Locale(false),
        (MessageFormat, "setLocale", "(Ljava/util/Locale;)V") => Self::Locale(true),
        (MessageFormat, "parse", "(Ljava/lang/String;)[Ljava/lang/Object;") => Self::Parse(false),
        (MessageFormat, "parse", PARSE_ARRAY) => Self::Parse(true),
        (MessageFormat, "parseObject", PARSE_OBJECT) => Self::ParseObjectAlias,
        (FieldPosition | ParsePosition, "<init>", "(I)V") => Self::PositionInit(class == ParsePosition),
        (FieldPosition, "<init>", "(Ljava/text/Format$Field;)V" | "(Ljava/text/Format$Field;I)V") => Self::AttributePosition(descriptor == "(Ljava/text/Format$Field;I)V"),
        (FieldPosition, "getFieldAttribute", "()Ljava/text/Format$Field;") => Self::GetAttribute,
        (FieldPosition, "getField", "()I") => Self::PositionField(0, false),
        (FieldPosition, "getBeginIndex", "()I") => Self::PositionField(1, false),
        (FieldPosition, "getEndIndex", "()I") => Self::PositionField(2, false),
        (FieldPosition, "setBeginIndex", "(I)V") => Self::PositionField(1, true),
        (FieldPosition, "setEndIndex", "(I)V") => Self::PositionField(2, true),
        (ParsePosition, "getIndex", "()I") => Self::PositionField(0, false),
        (ParsePosition, "getErrorIndex", "()I") => Self::PositionField(1, false),
        (ParsePosition, "setIndex", "(I)V") => Self::PositionField(0, true),
        (ParsePosition, "setErrorIndex", "(I)V") => Self::PositionField(1, true),
        (FieldPosition | ParsePosition, "equals", "(Ljava/lang/Object;)Z") => Self::PositionEquals(class == ParsePosition),
        (FieldPosition | ParsePosition, "hashCode", "()I") => Self::PositionHash(class == ParsePosition),
        (FieldPosition | ParsePosition, "toString", STRING) => Self::PositionText(class == ParsePosition),
        (ParseException, "<init>", "(Ljava/lang/String;I)V") => Self::ExceptionInit,
        (ParseException, "getErrorOffset", "()I") => Self::PositionField(ERROR_OFFSET, false),
        (CharacterAttribute | TextAttribute | FormatField | MessageField | NumberField, "<init>", "(Ljava/lang/String;)V") => Self::AttributeInit,
        (DateField, "<init>", "(Ljava/lang/String;I)V") => Self::DateFieldInit,
        (DateField, "ofCalendarField", "(I)Ljava/text/DateFormat$Field;") => Self::CalendarLookup,
        (CharacterAttribute, "equals", "(Ljava/lang/Object;)Z") => Self::AttributeEquals,
        (CharacterAttribute, "hashCode", "()I") => Self::AttributeHash,
        (CharacterAttribute | DateField | NumberField | MessageField, "readResolve", "()Ljava/lang/Object;") => Self::ResolveFormatField(class),
        (DateField, "getCalendarField", "()I") => Self::CalendarField,
        (TextAttribute, "readResolve", "()Ljava/lang/Object;") => Self::ResolveTextAttribute,
        (CharacterAttribute, "getName", STRING) => Self::AttributeName,
        (CharacterAttribute, "toString", STRING) => Self::AttributeString,
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(boundaries::Method::operation_signatures(class))
            .chain(character_iterator::Method::operation_signatures(class))
            .chain(attributed_string::Method::operation_signatures(class))
            .chain(attributed::Method::operation_signatures(class))
            .chain(bidi::Method::operation_signatures(class))
            .chain(choice::Method::operation_signatures(class))
            .chain(collator::Method::operation_signatures(class))
            .chain(regular::Method::operation_signatures(class))
            .chain(date_format::Method::operation_signatures(class))
            .chain(date_symbols::Method::operation_signatures(class))
            .chain(decimal_symbols::Method::operation_signatures(class))
            .chain(decimal_format::Method::operation_signatures(class))
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| boundaries::Method::operation(class, name, descriptor).map(Self::Boundary))
            .or_else(|| {
                character_iterator::Method::operation(class, name, descriptor)
                    .map(Self::CharacterIterator)
            })
            .or_else(|| regular::Method::operation(class, name, descriptor).map(Self::Regex))
            .or_else(|| attributed_string::Method::operation(class, name, descriptor).map(Self::AttributedStringOp))
            .or_else(|| attributed::Method::operation(class, name, descriptor).map(Self::Attributed))
            .or_else(|| bidi::Method::operation(class, name, descriptor).map(Self::BidiOp))
            .or_else(|| choice::Method::operation(class, name, descriptor).map(Self::Choice))
            .or_else(|| collator::Method::operation(class, name, descriptor).map(Self::Collator))
            .or_else(|| date_format::Method::operation(class, name, descriptor).map(Self::Date))
            .or_else(|| {
                date_symbols::Method::operation(class, name, descriptor).map(Self::DateSymbols)
            })
            .or_else(|| {
                decimal_symbols::Method::operation(class, name, descriptor)
                    .map(Self::DecimalSymbols)
            })
            .or_else(|| {
                decimal_format::Method::operation(class, name, descriptor).map(Self::Decimal)
            })
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::ChoiceStrict => 23,
            Self::DescribeFormat(ListFormat) => 22,
            Self::DescribeFormat(_) => 25,
            Self::ToolDescription => 19,
            Self::ToolFind | Self::ToolRun(_) | Self::ToolName | Self::ProviderNull(2 | 3) => 9,
            Self::Decimal(decimal_format::Method::Setting(crate::wasm::archive_runtime::decimal_format::STRICT,_)) => 23,
            Self::Decimal(decimal_format::Method::Describe(_)) => 19,
            Self::Decimal(decimal_format::Method::Init(4)) => 14,
            Self::Decimal(decimal_format::Method::Init(3)) | Self::CompactProvider => 12,
            Self::Regex(method) => method.since(),
            Self::DecimalSymbols(method) => method.since(),
            Self::Decimal(
                decimal_format::Method::Compact(_) | decimal_format::Method::Styles(_),
            ) => 12,
            _ => 8,
        }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Boundary(method) => method.access(),
            Self::CharacterIterator(method) => method.access(),
            Self::Collator(method) => method.access(),
            Self::Regex(method) => method.access(),
            Self::Date(method) => method.access(),
            Self::DateSymbols(method) => method.access(),
            Self::DecimalSymbols(method) => method.access(),
            Self::Decimal(method) => method.access(),
            Self::ToolFind | Self::CalendarLookup => PUBLIC | STATIC,
            Self::AttributeEquals | Self::AttributeHash => PUBLIC | FINAL,
            Self::ResolveFormatField(_) | Self::DateFieldInit => PROTECTED,
            Self::ToolRun(streams) => PUBLIC | crate::java::classfile::VARARGS | if streams { 0 } else { ABSTRACT },
            Self::ToolName | Self::Abstract | Self::Attributed(attributed::Method::Abstract) => PUBLIC | ABSTRACT,
            Self::FormatInit | Self::AttributeInit | Self::AttributeName | Self::ResolveTextAttribute => PROTECTED,
            Self::Choice(choice::Method::Step(Some(_))) => PUBLIC | STATIC | FINAL,
            Self::Choice(choice::Method::Step(None)) => PUBLIC | STATIC,
            Self::BidiOp(bidi::Method::Requires | bidi::Method::Reorder) => PUBLIC | STATIC,
            Self::StaticFormat | Self::Available(_) | Self::Forms(..) | Self::ListFactory(_) | Self::ListCustom | Self::Normalize(_) => PUBLIC | STATIC,
            Self::FormatOne | Self::FormatInto(_) => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let start = code.len();
        let mut locals = match self {
            Self::Normalize(test) => normalization::normalize(test, linker, &mut code)?,
            Self::ListFactory(default) => list::factory(default, linker, &mut code)?,
            Self::ListCustom => list::custom(linker, &mut code)?,
            Self::DescribeFormat(kind) => format_identity::describe(kind, class, linker, &mut code)?,
            Self::MessageIdentity(hash) => format_identity::message(class, hash, linker, &mut code)?,
            Self::ChoiceStrict => {
                let message = concat::word("ChoiceFormat does not utilize leniency when parsing", linker);
                throw_message(Builtin::UnsupportedOperationException, W::Call(message), linker, &mut code);
                vec![]
            }
            Self::ListEquals => list::equals(class, linker, &mut code)?,
            Self::ListHash => list::hash(class, linker, &mut code)?,
            Self::ListIterator => list::iterator(class, linker, &mut code)?,
            Self::ListLocale => {
                read(class, 0, 0, &mut code);
                code.push(W::Call(virtual_call(MessageFormat.builtin(), "getLocale", LOCALE, linker)?));
                vec![]
            }
            Self::ListPatterns => list::patterns(class, linker, &mut code)?,
            Self::FormatList => format_one(class, linker, &mut code)?,
            Self::Forms(form, values) => {
                if values {
                    super::enums::values(form.builtin(), linker, &mut code)?;
                } else {
                    super::enums::value_of(form.builtin(), linker, &mut code);
                }
                vec![]
            }
            Self::AnnotationInit => {
                put(class, 0, 0, W::LocalGet(1), &mut code);
                vec![]
            }
            Self::AnnotationValue => {
                read(class, 0, 0, &mut code);
                vec![]
            }
            Self::AnnotationText => normalization::annotation_text(class, linker, &mut code)?,
            Self::Boundary(method) => method.emit(class, linker, &mut code)?,
            Self::CharacterIterator(method) => method.emit(class, linker, &mut code)?,
            Self::Collator(method) => method.emit(class, linker, &mut code)?,
            Self::Regex(method) => method.emit(class, linker, &mut code)?,
            Self::Date(method) => method.emit(class, linker, &mut code)?,
            Self::DateSymbols(method) => method.emit(class, linker, &mut code)?,
            Self::DecimalSymbols(method) => method.emit(class, linker, &mut code)?,
            Self::Decimal(method) => method.emit(class, linker, &mut code)?,
            Self::ProviderNull(count) => {
                for arg in 1..=count { nonnull(arg, linker, &mut code); }
                code.push(W::RefNull(NULL_REF));
                Vec::new()
            }
            Self::CurrencyDisplay => util_spi::currency(class, linker, &mut code)?,
            Self::ToolDescription => util_spi::empty(class, linker, &mut code)?,
            Self::ToolFind => util_spi::find(class, linker, &mut code)?,
            Self::ToolRun(true) => util_spi::run(class, linker, &mut code)?,
            Self::ToolRun(false) | Self::ToolName | Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::FormatInit => Vec::new(),
            Self::Available(provider) => spi::available(Some(provider), linker, &mut code)?,
            Self::SupportsLocale => spi::supports_locale(linker, &mut code)?,
            Self::CompactProvider => spi::compact_error(linker, &mut code)?,
            Self::FormatOne => format_one(class, linker, &mut code)?,
            Self::Adapter(parse) => message::slots::adapter(class, parse, linker, &mut code)?,
            Self::AttributedStringOp(method) => method.emit(class, linker, &mut code)?,
            Self::Attributed(method) => method.emit(class, linker, &mut code)?,
            Self::BidiOp(method) => method.emit(class, linker, &mut code)?,
            Self::Choice(method) => method.emit(class, linker, &mut code)?,
            Self::Clone | Self::CloneMessage | Self::CloneDate => {
                let (clone, _) = linker.special_call(
                    class,
                    &MethodRef {
                        class: Builtin::Object.name().into(),
                        name: "clone".into(),
                        descriptor: "()Ljava/lang/Object;".into(),
                    },
                    false,
                )?;
                code.extend([W::LocalGet(0), W::Call(clone)]);
                if matches!(self, Self::CloneMessage) {
                    message::slots::clone_table(class, linker, &mut code)?
                } else if matches!(self, Self::CloneDate) {
                    let calendar = Builtin::Calendar(super::calendar::Class::Calendar);
                    let copy = virtual_call(calendar, "clone", "()Ljava/lang/Object;", linker)?;
                    code.extend([W::LocalTee(1), cast(class)]);
                    read(class, 0, date_format::CALENDAR, &mut code);
                    code.extend([
                        W::Call(copy),
                        write(class, date_format::CALENDAR),
                        W::LocalGet(1), cast(class),
                    ]);
                    read(class, 0, date_format::NUMBER, &mut code);
                    code.extend([
                        W::Call(linker.object_clone()),
                        write(class, date_format::NUMBER),
                        W::LocalGet(1),
                    ]);
                    vec![PAYLOAD]
                } else {
                    Vec::new()
                }
            }
            Self::ParseObject => position::parse_wrapper(class, false, linker, &mut code)?,
            Self::ParseObjectAlias => {
                let parse = virtual_call(MessageFormat.builtin(), "parse", PARSE_ARRAY, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(parse),
                ]);
                Vec::new()
            }
            Self::Init(locale) => message::init(class, locale, linker, &mut code)?,
            Self::StaticFormat => message::static_format(class, linker, &mut code)?,
            Self::FormatInto(generic) => message::format_into(class, generic, false, linker, &mut code)?,
            Self::Apply => message::apply(class, linker, &mut code)?,
            Self::Pattern => message::pattern(class, linker, &mut code)?,
            Self::Slots(method) => method.emit(class,linker,&mut code)?,
            Self::Locale(set) => message::locale(class, set, &mut code),
            Self::Parse(true) => position::parse_message(class, linker, &mut code)?,
            Self::Parse(false) => position::parse_wrapper(class, true, linker, &mut code)?,
            Self::PositionInit(parse) => {
                put(class, 0, 0, W::LocalGet(1), &mut code);
                if parse {
                    put(class, 0, 1, W::I32Const(-1), &mut code);
                }
                Vec::new()
            }
            Self::AttributePosition(id) => {
                put(
                    class,
                    0,
                    0,
                    if id { W::LocalGet(2) } else { W::I32Const(-1) },
                    &mut code,
                );
                put(class, 0, ATTRIBUTE_FIELD, W::LocalGet(1), &mut code);
                Vec::new()
            }
            Self::GetAttribute => {
                read(class, 0, ATTRIBUTE_FIELD, &mut code);
                Vec::new()
            }
            Self::PositionField(field, set) => {
                if set {
                    put(class, 0, field, W::LocalGet(1), &mut code);
                } else {
                    read(class, 0, field, &mut code);
                }
                Vec::new()
            }
            Self::PositionEquals(parse) => position::equals(class, parse, &mut code),
            Self::PositionHash(parse) => position::hash(class, parse, &mut code),
            Self::PositionText(parse) => position::as_string(class, parse, linker, &mut code)?,
            Self::ExceptionInit => {
                put(
                    class,
                    0,
                    exceptions::DETAIL_FIELD,
                    W::LocalGet(1),
                    &mut code,
                );
                put(class, 0, ERROR_OFFSET, W::LocalGet(2), &mut code);
                Vec::new()
            }
            Self::AttributeInit => {
                put(class, 0, 0, W::LocalGet(1), &mut code);
                Vec::new()
            }
            Self::DateFieldInit => {
                put(class, 0, 0, W::LocalGet(1), &mut code);
                put(class, 0, 1, W::LocalGet(2), &mut code);
                Vec::new()
            }
            Self::CalendarLookup => {
                text_attribute::calendar_field(class, linker, &mut code);
                Vec::new()
            }
            Self::AttributeEquals => {
                code.extend([W::LocalGet(0), W::LocalGet(1), W::RefEq]);
                Vec::new()
            }
            Self::AttributeHash => {
                code.extend([W::LocalGet(0), W::Call(super::instant::static_call(
                    class, Builtin::System, "identityHashCode", "(Ljava/lang/Object;)I", linker,
                )?)]);
                Vec::new()
            }
            Self::ResolveFormatField(owner) => {
                text_attribute::resolve_field(owner, class, linker, &mut code)?;
                Vec::new()
            }
            Self::CalendarField => {
                read(class, 0, 1, &mut code);
                Vec::new()
            }
            Self::ResolveTextAttribute => {
                text_attribute::resolve(class, linker, &mut code)?;
                Vec::new()
            }
            Self::AttributeName => {
                read(class, 0, 0, &mut code);
                Vec::new()
            }
            Self::AttributeString => {
                let get_class =
                    virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
                let name = virtual_call(Builtin::Class, "getName", STRING, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(get_class),
                    W::Call(name),
                    W::Call(concat::word("(", linker)),
                ]);
                read(class, 0, 0, &mut code);
                code.extend([
                    W::Call(concat::word(")", linker)),
                    W::Call(linker.concatenate_strings(4)),
                ]);
                Vec::new()
            }
        };
        code.push(W::End);
        spi::dispatch(self, class, linker, &mut locals, &mut code, start)?;
        Ok(Body::new(locals, code))
    }
}

fn format_one<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let buffer = linker.builtin_instance(Builtin::StringBuffer);
    let position = linker.builtin_instance(FieldPosition.builtin());
    let init = constructor(class, Builtin::StringBuffer, buffer, "()V", linker)?;
    let render = virtual_call(Format.builtin(), "format", FORMAT_BUFFER, linker)?;
    let text = virtual_call(Builtin::StringBuffer, "toString", STRING, linker)?;
    code.extend([
        W::StructNewDefault(buffer),
        W::LocalTee(2),
        W::Call(init),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::StructNewDefault(position),
        W::Call(render),
        W::Call(text),
    ]);
    Ok(vec![PAYLOAD])
}

fn constructor<R: Read + Seek>(
    from: u32,
    builtin: Builtin,
    target: u32,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let method = MethodRef {
        class: builtin.name().into(),
        name: "<init>".into(),
        descriptor: descriptor.into(),
    };
    Ok(linker
        .construct(from, &method, target, target)?
        .expect("text constructor"))
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn read(class: u32, local: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn write(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}

fn put(class: u32, local: u32, field: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(local), cast(class), value, write(class, field)]);
}

fn throw_message<R: Read + Seek>(
    exception: Builtin,
    message: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(exceptions::new_throwable(
        linker.exception(exception),
        W::RefNull(NULL_REF),
        message,
        false,
    ));
    code.push(W::Throw(TAG));
}

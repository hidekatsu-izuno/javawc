use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::archive_runtime::Import;

use super::{
    Body, Signature, Value, arrays,
    boxing::Primitive,
    classes::OBJECT,
    concat::{self, Argument},
    data::TextData,
    documents::streams::{self, CharsetArg},
    exceptions::{self, Builtin, PAYLOAD},
    link::{CONSTRUCTOR, Linker, NULL_REF},
    text::regular::StringOperation,
};

mod content;
pub(super) mod formatter;
mod string_case;
mod string_code_points;
pub(super) mod string_ranges;
mod string_replace;
pub(super) mod string_search;
use string_search::{Search, Start};

const VALUE: u32 = 0;

pub(super) fn literal(
    chars: u32,
    string: u32,
    global: u32,
    data: TextData,
    intern: Option<u32>,
) -> Body {
    let mut code = vec![
        W::GlobalGet(global),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(data.offset),
        W::I32Const(data.length),
        W::ArrayNewData {
            array_type_index: chars,
            array_data_index: data.segment,
        },
        W::StructNew(string),
    ];
    code.extend(intern.map(W::Call));
    code.extend([W::GlobalSet(global), W::End, W::GlobalGet(global), W::End]);
    Body::new([], code)
}

pub(super) fn system(
    stream: u32,
    globals: [Option<u32>; 2],
    initialized: [Option<u32>; 2],
    input: Option<super::resource::buffered::InputField>,
) -> Body {
    let mut code = Vec::new();
    if let Some(input) = input {
        input.initialize(&mut code);
    }
    for (index, (global, initialized)) in globals.into_iter().zip(initialized).enumerate() {
        if let (Some(global), Some(initialized)) = (global, initialized) {
            code.extend([
                W::GlobalGet(initialized),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            super::print_stream::console(stream, index as i32 + 1, &mut code);
            code.extend([
                W::GlobalSet(global),
                W::I32Const(1),
                W::GlobalSet(initialized),
                W::End,
            ]);
        }
    }
    code.push(W::End);
    Body::new([], code)
}

pub(super) fn stream_delegate<R: Read + Seek>(linker: &mut Linker<R>) -> (Signature, Body) {
    let mut code = Vec::new();
    for (base, field) in [
        (Builtin::FilterOutputStream, super::print_stream::OUT),
        (Builtin::FilterInputStream, super::resource::filter::IN),
    ] {
        let filter = linker.classes.load_builtin(base);
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(filter)),
            W::If(BlockType::Empty),
        ]);
        super::documents::field(filter, field, 0, &mut code);
        code.extend([W::Return, W::End]);
    }
    code.extend([W::RefNull(NULL_REF), W::End]);
    (
        Signature {
            params: vec![Value::Ref(OBJECT)],
            result: Some(Value::Ref(OBJECT)),
        },
        Body::new([], code),
    )
}

#[derive(Clone, Copy)]
pub(super) enum StringMethod {
    Empty,
    Copy,
    FromChars { range: bool },
    FromCodePoints,
    FromBytes { range: bool, charset: CharsetArg },
    GetBytes(CharsetArg),
    GetChars,
    ToCharArray,
    Intern,
    Length,
    IsEmpty,
    IsBlank,
    Concat,
    Repeat,
    Contains,
    ContentEquals,
    Search(Search),
    CharAt,
    CodePointAt,
    CodePointCount,
    CodePointBefore,
    CharacterStream(bool),
    Substring { end: bool },
    Trim,
    Strip { leading: bool, trailing: bool },
    ChangeCase { upper: bool, locale: bool },
    CompareCase(string_case::Comparison),
    Affix { suffix: bool, offset: bool },
    Regex(StringOperation),
    Equals,
    Compare { bridge: bool },
    HashCode,
    ToString,
    ValueOf(Argument),
    ValueOfChars { range: bool },
    Format { locale: bool },
    Formatted,
    Join(bool),
    Replace(bool),
}

impl StringMethod {
    const OPERATIONS: &[(&str, &str, Self)] = &[
        ("replace", "(CC)Ljava/lang/String;", Self::Replace(false)),
        (
            "replace",
            "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Ljava/lang/String;",
            Self::Replace(true),
        ),
        (
            "join",
            "(Ljava/lang/CharSequence;[Ljava/lang/CharSequence;)Ljava/lang/String;",
            Self::Join(false),
        ),
        (
            "join",
            "(Ljava/lang/CharSequence;Ljava/lang/Iterable;)Ljava/lang/String;",
            Self::Join(true),
        ),
        (
            "format",
            "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;",
            Self::Format { locale: false },
        ),
        (
            "format",
            "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;",
            Self::Format { locale: true },
        ),
        (
            "formatted",
            "([Ljava/lang/Object;)Ljava/lang/String;",
            Self::Formatted,
        ),
        ("<init>", "()V", Self::Empty),
        ("<init>", "(Ljava/lang/String;)V", Self::Copy),
        ("<init>", "([C)V", Self::FromChars { range: false }),
        ("<init>", "([CII)V", Self::FromChars { range: true }),
        ("<init>", "([III)V", Self::FromCodePoints),
        (
            "<init>",
            "([B)V",
            Self::FromBytes {
                range: false,
                charset: CharsetArg::Default,
            },
        ),
        (
            "<init>",
            "([BII)V",
            Self::FromBytes {
                range: true,
                charset: CharsetArg::Default,
            },
        ),
        (
            "<init>",
            "([BLjava/lang/String;)V",
            Self::FromBytes {
                range: false,
                charset: CharsetArg::Name,
            },
        ),
        (
            "<init>",
            "([BIILjava/lang/String;)V",
            Self::FromBytes {
                range: true,
                charset: CharsetArg::Name,
            },
        ),
        (
            "<init>",
            "([BLjava/nio/charset/Charset;)V",
            Self::FromBytes {
                range: false,
                charset: CharsetArg::Object,
            },
        ),
        (
            "<init>",
            "([BIILjava/nio/charset/Charset;)V",
            Self::FromBytes {
                range: true,
                charset: CharsetArg::Object,
            },
        ),
        ("getBytes", "()[B", Self::GetBytes(CharsetArg::Default)),
        (
            "getBytes",
            "(Ljava/lang/String;)[B",
            Self::GetBytes(CharsetArg::Name),
        ),
        (
            "getBytes",
            "(Ljava/nio/charset/Charset;)[B",
            Self::GetBytes(CharsetArg::Object),
        ),
        ("length", "()I", Self::Length),
        ("toCharArray", "()[C", Self::ToCharArray),
        ("intern", "()Ljava/lang/String;", Self::Intern),
        ("isEmpty", "()Z", Self::IsEmpty),
        (
            "concat",
            "(Ljava/lang/String;)Ljava/lang/String;",
            Self::Concat,
        ),
        ("repeat", "(I)Ljava/lang/String;", Self::Repeat),
        ("contains", "(Ljava/lang/CharSequence;)Z", Self::Contains),
        (
            "contentEquals",
            "(Ljava/lang/CharSequence;)Z",
            Self::ContentEquals,
        ),
        (
            "contentEquals",
            "(Ljava/lang/StringBuffer;)Z",
            Self::ContentEquals,
        ),
        (
            "indexOf",
            "(I)I",
            Self::Search(Search::new(false, false, Start::Unspecified)),
        ),
        (
            "indexOf",
            "(II)I",
            Self::Search(Search::new(false, false, Start::Offset)),
        ),
        (
            "indexOf",
            "(III)I",
            Self::Search(Search::new(false, false, Start::Range)),
        ),
        (
            "indexOf",
            "(Ljava/lang/String;)I",
            Self::Search(Search::new(true, false, Start::Unspecified)),
        ),
        (
            "indexOf",
            "(Ljava/lang/String;I)I",
            Self::Search(Search::new(true, false, Start::Offset)),
        ),
        (
            "indexOf",
            "(Ljava/lang/String;II)I",
            Self::Search(Search::new(true, false, Start::Range)),
        ),
        (
            "lastIndexOf",
            "(I)I",
            Self::Search(Search::new(false, true, Start::Unspecified)),
        ),
        (
            "lastIndexOf",
            "(II)I",
            Self::Search(Search::new(false, true, Start::Offset)),
        ),
        (
            "lastIndexOf",
            "(Ljava/lang/String;)I",
            Self::Search(Search::new(true, true, Start::Unspecified)),
        ),
        (
            "lastIndexOf",
            "(Ljava/lang/String;I)I",
            Self::Search(Search::new(true, true, Start::Offset)),
        ),
        ("charAt", "(I)C", Self::CharAt),
        ("isBlank", "()Z", Self::IsBlank),
        ("getChars", "(II[CI)V", Self::GetChars),
        ("codePointAt", "(I)I", Self::CodePointAt),
        ("codePointCount", "(II)I", Self::CodePointCount),
        ("codePointBefore", "(I)I", Self::CodePointBefore),
        (
            "chars",
            "()Ljava/util/stream/IntStream;",
            Self::CharacterStream(false),
        ),
        (
            "codePoints",
            "()Ljava/util/stream/IntStream;",
            Self::CharacterStream(true),
        ),
        ("trim", "()Ljava/lang/String;", Self::Trim),
        (
            "strip",
            "()Ljava/lang/String;",
            Self::Strip {
                leading: true,
                trailing: true,
            },
        ),
        (
            "stripLeading",
            "()Ljava/lang/String;",
            Self::Strip {
                leading: true,
                trailing: false,
            },
        ),
        (
            "stripTrailing",
            "()Ljava/lang/String;",
            Self::Strip {
                leading: false,
                trailing: true,
            },
        ),
        (
            "toLowerCase",
            "()Ljava/lang/String;",
            Self::ChangeCase {
                upper: false,
                locale: false,
            },
        ),
        (
            "toLowerCase",
            "(Ljava/util/Locale;)Ljava/lang/String;",
            Self::ChangeCase {
                upper: false,
                locale: true,
            },
        ),
        (
            "toUpperCase",
            "()Ljava/lang/String;",
            Self::ChangeCase {
                upper: true,
                locale: false,
            },
        ),
        (
            "toUpperCase",
            "(Ljava/util/Locale;)Ljava/lang/String;",
            Self::ChangeCase {
                upper: true,
                locale: true,
            },
        ),
        (
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            Self::CompareCase(string_case::Comparison::Equals),
        ),
        (
            "compareToIgnoreCase",
            "(Ljava/lang/String;)I",
            Self::CompareCase(string_case::Comparison::Compare),
        ),
        (
            "regionMatches",
            "(ILjava/lang/String;II)Z",
            Self::CompareCase(string_case::Comparison::Region(false)),
        ),
        (
            "regionMatches",
            "(ZILjava/lang/String;II)Z",
            Self::CompareCase(string_case::Comparison::Region(true)),
        ),
        (
            "startsWith",
            "(Ljava/lang/String;)Z",
            Self::Affix {
                suffix: false,
                offset: false,
            },
        ),
        (
            "startsWith",
            "(Ljava/lang/String;I)Z",
            Self::Affix {
                suffix: false,
                offset: true,
            },
        ),
        (
            "endsWith",
            "(Ljava/lang/String;)Z",
            Self::Affix {
                suffix: true,
                offset: false,
            },
        ),
        (
            "substring",
            "(I)Ljava/lang/String;",
            Self::Substring { end: false },
        ),
        (
            "substring",
            "(II)Ljava/lang/String;",
            Self::Substring { end: true },
        ),
        (
            "subSequence",
            "(II)Ljava/lang/CharSequence;",
            Self::Substring { end: true },
        ),
        (
            "split",
            "(Ljava/lang/String;)[Ljava/lang/String;",
            Self::Regex(StringOperation::Split {
                limit: false,
                delimiters: false,
            }),
        ),
        (
            "split",
            "(Ljava/lang/String;I)[Ljava/lang/String;",
            Self::Regex(StringOperation::Split {
                limit: true,
                delimiters: false,
            }),
        ),
        (
            "splitWithDelimiters",
            "(Ljava/lang/String;I)[Ljava/lang/String;",
            Self::Regex(StringOperation::Split {
                limit: true,
                delimiters: true,
            }),
        ),
        (
            "matches",
            "(Ljava/lang/String;)Z",
            Self::Regex(StringOperation::Matches),
        ),
        (
            "replaceFirst",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            Self::Regex(StringOperation::Replace(false)),
        ),
        (
            "replaceAll",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            Self::Regex(StringOperation::Replace(true)),
        ),
        ("equals", "(Ljava/lang/Object;)Z", Self::Equals),
        (
            "compareTo",
            "(Ljava/lang/String;)I",
            Self::Compare { bridge: false },
        ),
        (
            "compareTo",
            "(Ljava/lang/Object;)I",
            Self::Compare { bridge: true },
        ),
        ("hashCode", "()I", Self::HashCode),
        ("toString", "()Ljava/lang/String;", Self::ToString),
        (
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            Self::ValueOf(Argument::Object),
        ),
        (
            "valueOf",
            "([C)Ljava/lang/String;",
            Self::ValueOfChars { range: false },
        ),
        (
            "valueOf",
            "([CII)Ljava/lang/String;",
            Self::ValueOfChars { range: true },
        ),
        (
            "copyValueOf",
            "([C)Ljava/lang/String;",
            Self::ValueOfChars { range: false },
        ),
        (
            "copyValueOf",
            "([CII)Ljava/lang/String;",
            Self::ValueOfChars { range: true },
        ),
        (
            "valueOf",
            "(Z)Ljava/lang/String;",
            Self::ValueOf(Argument::Primitive(Primitive::Boolean)),
        ),
        (
            "valueOf",
            "(C)Ljava/lang/String;",
            Self::ValueOf(Argument::Primitive(Primitive::Char)),
        ),
        (
            "valueOf",
            "(I)Ljava/lang/String;",
            Self::ValueOf(Argument::Primitive(Primitive::Int)),
        ),
        (
            "valueOf",
            "(J)Ljava/lang/String;",
            Self::ValueOf(Argument::Primitive(Primitive::Long)),
        ),
        (
            "valueOf",
            "(F)Ljava/lang/String;",
            Self::ValueOf(Argument::Primitive(Primitive::Float)),
        ),
        (
            "valueOf",
            "(D)Ljava/lang/String;",
            Self::ValueOf(Argument::Primitive(Primitive::Double)),
        ),
    ];

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::OPERATIONS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::OPERATIONS
            .iter()
            .find(|&&(method, signature, _)| (method, signature) == (name, descriptor))
            .map(|&(_, _, operation)| operation)
    }

    pub fn is_static(&self) -> bool {
        matches!(
            self,
            Self::ValueOf(_) | Self::ValueOfChars { .. } | Self::Format { .. } | Self::Join(_)
        )
    }

    pub fn is_bridge(&self) -> bool {
        matches!(self, Self::Compare { bridge: true })
    }

    pub fn is_varargs(&self) -> bool {
        matches!(
            self,
            Self::Format { .. } | Self::Formatted | Self::Join(false)
        )
    }

    pub fn since(&self) -> u16 {
        if matches!(self, Self::IsBlank | Self::Repeat | Self::Strip { .. }) {
            return 11;
        }
        if matches!(self, Self::Formatted) {
            return 15;
        }
        if let Self::Regex(operation) = self {
            return operation.since();
        }
        if matches!(
            self,
            Self::Search(Search {
                start: Start::Range,
                ..
            })
        ) {
            21
        } else {
            8
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        string: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let chars = linker.classes.load("[C")?;
        let mut locals = Vec::new();
        match self {
            Self::Replace(sequence) => locals.extend(string_replace::emit(
                sequence, string, chars, linker, &mut code,
            )?),
            Self::Join(iterable) => {
                locals.extend(super::joiner::string_join(iterable, linker, &mut code)?)
            }
            Self::Format { locale } => {
                locals.extend(formatter::format(locale, string, linker, &mut code)?)
            }
            Self::Formatted => locals.extend(formatter::format(false, string, linker, &mut code)?),
            Self::FromBytes { range, charset } => locals.extend(streams::string_decode(
                string, range, charset, linker, &mut code,
            )?),
            Self::GetBytes(charset) => {
                locals.extend(streams::string_encode(charset, linker, &mut code)?)
            }
            Self::ToCharArray => {
                code.extend(text(0, string, chars));
                code.push(W::Call(linker.array_helper(arrays::Helper::Clone)));
            }
            Self::Intern => {
                code.extend([
                    W::LocalGet(0),
                    W::RefCastNonNull(HeapType::Concrete(string)),
                ]);
                code.extend(text(0, string, chars));
                code.push(W::Call(linker.import(Import::StringIntern)));
            }
            Self::Empty => {
                let empty = linker.string_literal(&[]).1;
                code.extend([
                    W::LocalGet(0),
                    W::RefCastNonNull(HeapType::Concrete(string)),
                ]);
                code.extend([
                    W::Call(empty),
                    W::RefCastNonNull(HeapType::Concrete(string)),
                    W::StructGet {
                        struct_type_index: string,
                        field_index: VALUE,
                    },
                    W::StructSet {
                        struct_type_index: string,
                        field_index: VALUE,
                    },
                ]);
            }
            Self::Copy => {
                code.push(W::LocalGet(1));
                exceptions::check_nonnull(
                    &mut code,
                    1,
                    linker.exception(Builtin::NullPointerException),
                );
                code.extend([
                    W::Drop,
                    W::LocalGet(0),
                    W::RefCastNonNull(HeapType::Concrete(string)),
                ]);
                code.extend(text(1, string, chars));
                code.push(W::StructSet {
                    struct_type_index: string,
                    field_index: VALUE,
                });
            }
            Self::FromChars { range } => {
                copy_chars(string, chars, range, linker, &mut code);
                locals.extend([ValType::I32, PAYLOAD]);
            }
            Self::FromCodePoints => locals.extend(string_code_points::construct(
                string, chars, linker, &mut code,
            )?),
            Self::Length | Self::IsEmpty => {
                code.extend(text(0, string, chars));
                code.push(W::ArrayLen);
                if matches!(self, Self::IsEmpty) {
                    code.push(W::I32Eqz);
                }
            }
            Self::IsBlank => {
                locals.extend(string_ranges::is_blank(string, chars, linker, &mut code)?)
            }
            Self::Concat => {
                super::documents::nonnull(1, linker, &mut code);
                code.extend(text(1, string, chars));
                code.extend([
                    W::ArrayLen,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(linker.concatenate_strings(2)),
                ]);
            }
            Self::Repeat => {
                locals.extend(string_ranges::repeat(string, chars, linker, &mut code)?);
            }
            Self::Search(search) => locals.extend(search.emit(string, chars, linker, &mut code)),
            Self::Contains => {
                let stringify = super::documents::virtual_call(
                    Builtin::Language(super::language::Class::CharSequence),
                    "toString",
                    "()Ljava/lang/String;",
                    linker,
                )?;
                let index = super::documents::virtual_call(
                    Builtin::String,
                    "indexOf",
                    "(Ljava/lang/String;)I",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(stringify),
                    W::Call(index),
                    W::I32Const(0),
                    W::I32GeS,
                ]);
            }
            Self::ContentEquals => {
                locals.extend(content::equals(string, chars, linker, &mut code)?)
            }
            Self::ChangeCase { upper, locale } => {
                locals.extend(string_case::change(
                    string, chars, upper, locale, linker, &mut code,
                )?);
            }
            Self::CompareCase(comparison) => comparison.emit(string, chars, linker, &mut code),
            Self::GetChars => {
                locals.extend(string_ranges::get_chars(string, chars, linker, &mut code))
            }
            Self::CodePointCount => {
                locals.extend(string_code_points::count(string, chars, linker, &mut code));
            }
            Self::CodePointBefore => {
                locals.extend(string_code_points::before(string, chars, linker, &mut code));
            }
            Self::CharacterStream(points) => {
                locals.extend(super::streams::string_stream(
                    points, string, chars, linker, &mut code,
                ));
            }
            Self::CharAt | Self::CodePointAt => {
                code.extend(text(0, string, chars));
                code.push(W::LocalSet(2));
                arrays::check_index(
                    2,
                    1,
                    linker.exception(Builtin::StringIndexOutOfBoundsException),
                    &mut code,
                );
                code.extend([
                    W::LocalGet(2),
                    W::RefCastNonNull(HeapType::Concrete(chars)),
                    W::LocalGet(1),
                    W::ArrayGetU(chars),
                ]);
                locals.push(PAYLOAD);
                if matches!(self, Self::CodePointAt) {
                    code_point_at(chars, &mut code);
                    locals.extend([ValType::I32, ValType::I32]);
                }
            }
            Self::Substring { end } => {
                let (limit, array, length, result) = if end { (2, 3, 4, 5) } else { (2, 3, 2, 4) };
                code.extend(text(0, string, chars));
                code.extend([
                    W::LocalTee(array),
                    W::RefCastNonNull(HeapType::Concrete(chars)),
                    W::ArrayLen,
                    W::LocalSet(length),
                ]);
                code.extend([
                    W::LocalGet(limit),
                    W::LocalGet(length),
                    W::I32GtU,
                    W::LocalGet(1),
                    W::LocalGet(limit),
                    W::I32GtU,
                    W::I32Or,
                    W::If(BlockType::Empty),
                ]);
                if linker.classes.target_release() == 8 {
                    code.extend([W::LocalGet(limit), W::LocalGet(1), W::I32Sub]);
                    if end {
                        code.extend([
                            W::LocalGet(limit),
                            W::LocalGet(limit),
                            W::LocalGet(length),
                            W::I32LeS,
                            W::LocalGet(limit),
                            W::LocalGet(1),
                            W::I32Sub,
                            W::I32Const(0),
                            W::I32LtS,
                            W::I32And,
                            W::Select,
                        ]);
                    }
                    code.extend([
                        W::LocalGet(1),
                        W::LocalGet(1),
                        W::I32Const(0),
                        W::I32GeS,
                        W::Select,
                        W::LocalSet(limit),
                    ]);
                    string_ranges::throw_indices(
                        [string, chars],
                        &[("String index out of range: ", limit)],
                        linker,
                        &mut code,
                    );
                } else {
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::StringIndexOutOfBoundsException),
                    ));
                }
                code.extend([
                    W::End,
                    W::LocalGet(1),
                    W::I32Eqz,
                    W::LocalGet(limit),
                    W::LocalGet(length),
                    W::I32Eq,
                    W::I32And,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Return,
                    W::End,
                    W::LocalGet(limit),
                    W::LocalGet(1),
                    W::I32Sub,
                    W::ArrayNewDefault(chars),
                    W::LocalTee(result),
                    W::RefCastNonNull(HeapType::Concrete(chars)),
                    W::I32Const(0),
                    W::LocalGet(array),
                    W::RefCastNonNull(HeapType::Concrete(chars)),
                    W::LocalGet(1),
                    W::LocalGet(limit),
                    W::LocalGet(1),
                    W::I32Sub,
                    W::ArrayCopy {
                        array_type_index_dst: chars,
                        array_type_index_src: chars,
                    },
                    W::LocalGet(result),
                    W::StructNew(string),
                ]);
                locals.extend(if end {
                    [PAYLOAD, ValType::I32, PAYLOAD]
                } else {
                    [ValType::I32, PAYLOAD, PAYLOAD]
                });
            }
            Self::Trim | Self::Strip { .. } => {
                trim(self, string, chars, linker, &mut code)?;
                locals.extend([PAYLOAD, ValType::I32, ValType::I32]);
            }
            Self::Affix { suffix, offset } => {
                super::documents::nonnull(1, linker, &mut code);
                affix(string, chars, suffix, offset, &mut code);
                locals.extend([PAYLOAD, PAYLOAD, ValType::I32, ValType::I32, ValType::I32]);
            }
            Self::Regex(operation) => operation.emit(string, linker, &mut code)?,
            Self::Equals => {
                equals(string, chars, &mut code);
                locals.extend([PAYLOAD, PAYLOAD, ValType::I32, ValType::I32]);
            }
            Self::Compare { bridge } => {
                super::documents::nonnull(1, linker, &mut code);
                if bridge {
                    code.push(W::LocalGet(1));
                    linker.checked_cast(string, 2, &mut code);
                    code.push(W::Drop);
                }
                compare(string, chars, &mut code);
                locals.extend([PAYLOAD, PAYLOAD, ValType::I32, ValType::I32]);
            }
            Self::HashCode => {
                hash_code(string, chars, &mut code);
                locals.extend([PAYLOAD, ValType::I32, ValType::I32, ValType::I32]);
            }
            Self::ToString => code.push(W::LocalGet(0)),
            Self::ValueOf(Argument::Object) => {
                concat::object_string(0, linker, &mut code)?;
            }
            Self::ValueOf(Argument::Primitive(Primitive::Boolean)) => {
                concat::boolean_string(0, linker, &mut code);
            }
            Self::ValueOf(argument) => {
                concat::argument_chars(argument, 0, string, chars, linker, &mut code)?;
                code.push(W::StructNew(string));
            }
            Self::ValueOfChars { range } => {
                let argument_count = if range { 3 } else { 1 };
                let target = MethodRef {
                    class: Builtin::String.name().into(),
                    name: CONSTRUCTOR.into(),
                    descriptor: if range { "([CII)V" } else { "([C)V" }.into(),
                };
                let constructor = linker
                    .construct(string, &target, string, string)?
                    .expect("String has a Wasm constructor");
                code.extend([W::StructNewDefault(string), W::LocalTee(argument_count)]);
                code.extend((0..argument_count).map(W::LocalGet));
                code.extend([W::Call(constructor), W::LocalGet(argument_count)]);
                locals.push(PAYLOAD);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn trim<R: Read + Seek>(
    method: StringMethod,
    string: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const ARRAY: u32 = 1;
    const FIRST: u32 = 2;
    const END: u32 = 3;
    code.extend(text(0, string, chars));
    code.extend([
        W::LocalTee(ARRAY),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::ArrayLen,
        W::LocalSet(END),
    ]);
    let (leading, trailing, whitespace) = match method {
        StringMethod::Strip { leading, trailing } => (
            leading,
            trailing,
            Some(string_ranges::whitespace(string, linker)?),
        ),
        _ => (true, true, None),
    };
    for from_end in [false, true] {
        if !(if from_end { trailing } else { leading }) {
            continue;
        }
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(FIRST),
            W::LocalGet(END),
            W::I32Eq,
            W::BrIf(1),
            W::LocalGet(ARRAY),
            W::RefCastNonNull(HeapType::Concrete(chars)),
        ]);
        if from_end {
            code.extend([W::LocalGet(END), W::I32Const(1), W::I32Sub]);
        } else {
            code.push(W::LocalGet(FIRST));
        }
        let (edge, delta) = if from_end { (END, -1) } else { (FIRST, 1) };
        code.push(W::ArrayGetU(chars));
        if let Some(test) = whitespace {
            code.extend([W::Call(test), W::I32Eqz]);
        } else {
            code.extend([W::I32Const(0x20), W::I32GtU]);
        }
        code.extend([
            W::BrIf(1),
            W::LocalGet(edge),
            W::I32Const(delta),
            W::I32Add,
            W::LocalSet(edge),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    if whitespace.is_some() || linker.classes.target_release() >= 17 {
        code.extend([W::LocalGet(FIRST), W::LocalGet(END), W::I32Eq]);
        // With an empty receiver, one-sided stripping keeps the receiver
        // from Java 17 onward. Java 11 returns the shared empty literal.
        if whitespace.is_none() || (!(leading && trailing) && linker.classes.target_release() >= 17)
        {
            code.extend([
                W::LocalGet(ARRAY),
                W::RefCastNonNull(HeapType::Concrete(chars)),
                W::ArrayLen,
                W::I32Eqz,
                W::I32Eqz,
                W::I32And,
            ]);
        }
        code.extend([
            W::If(BlockType::Empty),
            W::Call(linker.string_literal(&[]).1),
            W::Return,
            W::End,
        ]);
    }
    let substring = super::documents::virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(FIRST),
        W::LocalGet(END),
        W::Call(substring),
    ]);
    Ok(())
}

fn affix(string: u32, chars: u32, suffix: bool, explicit_offset: bool, code: &mut Vec<W<'static>>) {
    let array = 2 + u32::from(explicit_offset);
    let pattern = array + 1;
    let length = array + 2;
    let offset = array + 3;
    let index = array + 4;
    let cast = W::RefCastNonNull(HeapType::Concrete(chars));
    code.extend(text(1, string, chars));
    code.extend([
        W::LocalTee(pattern),
        cast.clone(),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    code.extend(text(0, string, chars));
    code.extend([
        W::LocalTee(array),
        cast.clone(),
        W::ArrayLen,
        W::LocalGet(length),
        W::I32Sub,
    ]);
    if suffix {
        code.extend([W::LocalTee(offset), W::I32Const(0), W::I32LtS]);
    } else {
        let requested_offset = if explicit_offset {
            W::LocalGet(2)
        } else {
            W::I32Const(0)
        };
        code.extend([
            requested_offset,
            W::LocalTee(offset),
            W::I32LtS,
            W::LocalGet(offset),
            W::I32Const(0),
            W::I32LtS,
            W::I32Or,
        ]);
    }
    code.extend([
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(array),
        cast.clone(),
        W::LocalGet(offset),
        W::LocalGet(index),
        W::I32Add,
        W::ArrayGetU(chars),
        W::LocalGet(pattern),
        cast,
        W::LocalGet(index),
        W::ArrayGetU(chars),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(1),
    ]);
}

fn copy_chars<R: Read + Seek>(
    string: u32,
    chars: u32,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let length = if range { 4 } else { 2 };
    let copy = length + 1;
    let count = if range { 3 } else { length };
    let offset = if range {
        W::LocalGet(2)
    } else {
        W::I32Const(0)
    };
    code.push(W::LocalGet(1));
    exceptions::check_nonnull(code, 1, linker.exception(Builtin::NullPointerException));
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    if range {
        code.extend([
            offset.clone(),
            W::LocalGet(length),
            W::I32GtU,
            W::LocalGet(count),
            W::LocalGet(length),
            offset.clone(),
            W::I32Sub,
            W::I32GtU,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::StringIndexOutOfBoundsException),
        ));
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(count),
        W::ArrayNewDefault(chars),
        W::LocalTee(copy),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::I32Const(0),
        W::LocalGet(1),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        offset,
        W::LocalGet(count),
        W::ArrayCopy {
            array_type_index_dst: chars,
            array_type_index_src: chars,
        },
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(string)),
        W::LocalGet(copy),
        W::StructSet {
            struct_type_index: string,
            field_index: VALUE,
        },
    ]);
}

pub(super) fn text(local: u32, string: u32, chars: u32) -> [W<'static>; 4] {
    let [cast, get, array] = backing(string, chars);
    [W::LocalGet(local), cast, get, array]
}

pub(super) fn backing(string: u32, chars: u32) -> [W<'static>; 3] {
    [
        W::RefCastNonNull(HeapType::Concrete(string)),
        W::StructGet {
            struct_type_index: string,
            field_index: VALUE,
        },
        W::RefCastNonNull(HeapType::Concrete(chars)),
    ]
}

fn code_point_at(chars: u32, code: &mut Vec<W<'static>>) {
    let (index, array, high, low) = (1, 2, 3, 4);
    code.extend([
        W::LocalTee(high),
        W::I32Const(0xd800),
        W::I32Sub,
        W::I32Const(0x400),
        W::I32LtU,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(array),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::ArrayLen,
        W::I32LtU,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(array),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::ArrayGetU(chars),
        W::LocalTee(low),
        W::I32Const(0xdc00),
        W::I32Sub,
        W::I32Const(0x400),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::LocalGet(high),
        W::I32Const(0xd800),
        W::I32Sub,
        W::I32Const(10),
        W::I32Shl,
        W::LocalGet(low),
        W::I32Const(0xdc00),
        W::I32Sub,
        W::I32Add,
        W::I32Const(0x10000),
        W::I32Add,
        W::LocalSet(high),
        W::End,
        W::End,
        W::LocalGet(high),
    ]);
}

fn equals(string: u32, chars: u32, code: &mut Vec<W<'static>>) {
    let (left, right, length, index) = (2, 3, 4, 5);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(string)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    code.extend(text(0, string, chars));
    code.extend([
        W::LocalTee(left),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::ArrayLen,
        W::LocalTee(length),
    ]);
    code.extend(text(1, string, chars));
    code.extend([
        W::LocalTee(right),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::ArrayLen,
        W::I32Ne,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    begin_string_loop(length, index, code);
    code.extend(unit(left, index, chars));
    code.extend(unit(right, index, chars));
    code.extend([
        W::I32Ne,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    end_string_loop(index, code);
    code.push(W::I32Const(1));
}

fn hash_code(string: u32, chars: u32, code: &mut Vec<W<'static>>) {
    let (value, length, index, hash) = (1, 2, 3, 4);
    code.extend(text(0, string, chars));
    code.extend([
        W::LocalTee(value),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    begin_string_loop(length, index, code);
    code.extend([W::LocalGet(hash), W::I32Const(31), W::I32Mul]);
    code.extend(unit(value, index, chars));
    code.extend([W::I32Add, W::LocalSet(hash)]);
    end_string_loop(index, code);
    code.push(W::LocalGet(hash));
}

fn unit(array: u32, index: u32, chars: u32) -> [W<'static>; 4] {
    [
        W::LocalGet(array),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::LocalGet(index),
        W::ArrayGetU(chars),
    ]
}

fn begin_string_loop(length: u32, index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
    ]);
}

fn end_string_loop(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

fn compare(string: u32, chars: u32, code: &mut Vec<W<'static>>) {
    const LEFT: u32 = 2;
    const RIGHT: u32 = 3;
    const INDEX: u32 = 4;
    const DIFFERENCE: u32 = 5;
    let cast = W::RefCastNonNull(HeapType::Concrete(chars));
    code.extend(text(0, string, chars));
    code.push(W::LocalSet(LEFT));
    code.extend(text(1, string, chars));
    code.extend([
        W::LocalSet(RIGHT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LEFT),
        cast.clone(),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(INDEX),
        W::LocalGet(RIGHT),
        cast.clone(),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(LEFT),
        cast.clone(),
        W::LocalGet(INDEX),
        W::ArrayGetU(chars),
        W::LocalGet(RIGHT),
        cast.clone(),
        W::LocalGet(INDEX),
        W::ArrayGetU(chars),
        W::I32Sub,
        W::LocalTee(DIFFERENCE),
        W::If(BlockType::Empty),
        W::LocalGet(DIFFERENCE),
        W::Return,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(LEFT),
        cast.clone(),
        W::ArrayLen,
        W::LocalGet(RIGHT),
        cast,
        W::ArrayLen,
        W::I32Sub,
    ]);
}

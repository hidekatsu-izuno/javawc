//! XML actions use the DOM and XPath runtime directly. Variable names and
//! their scopes are fixed in the translation unit, values are per evaluation.
use super::{VerificationType as Type, functions::skip, *};
use anyhow::Context;

pub(crate) struct XPath {
    pub expression: String,
    pub variables: Vec<Value>,
    pub mode: u8,
}
pub(crate) struct XmlParse {
    pub var: Option<(String, Scope)>,
    pub dom: Option<(String, Scope)>,
    pub doc: Option<Value>,
    pub system_id: Option<Value>,
    pub filter: Option<Value>,
}

const PATH: &str = "javawc/internal/JstlPath";
const MAP: &str = "java/util/HashMap";
const READER: &str = "java/io/Reader";
const SOURCE: &str = "org/xml/sax/InputSource";
const FACTORY: &str = "javax/xml/parsers/DocumentBuilderFactory";
const BUILDER: &str = "javax/xml/parsers/DocumentBuilder";

impl XPath {
    pub(super) fn emit(&self, pool: &mut Pool, code: &mut Code, h: &mut Helpers<'_>) -> Result<()> {
        code.indexed(0xbb, pool.class(PATH)?, 0, 1)?;
        code.op(&[0x59], 1, 2)?;
        if self.variables.is_empty() {
            code.op(&[0x01], 0, 1)?;
        } else {
            code.indexed(0xbb, pool.class(MAP)?, 0, 1)?;
            code.op(&[0x59], 1, 2)?;
            code.indexed(0xb7, pool.member(10, MAP, "<init>", "()V")?, 1, 0)?;
            let put = pool.member(
                10,
                MAP,
                "put",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            )?;
            for (index, binding) in self.variables.iter().enumerate() {
                code.op(&[0x59], 1, 2)?;
                literal(pool, code, &format!("v{index}"))?;
                binding.emit_raw(pool, code, h)?;
                code.indexed(0xb6, put, 3, 1)?;
                code.op(&[0x57], 1, 0)?;
            }
        }
        code.indexed(
            0xb7,
            pool.member(10, PATH, "<init>", "(Ljava/util/Map;)V")?,
            2,
            0,
        )?;
        literal(pool, code, &self.expression)?;
        if let Some(slot) = h.xml_context() {
            h.load_input(code, slot, false)?;
        } else {
            code.op(&[0x01], 0, 1)?;
        }
        code.op(&[0x03 + self.mode], 0, 1)?;
        code.indexed(
            0xb6,
            pool.member(
                10,
                PATH,
                "select",
                "(Ljava/lang/String;Ljava/lang/Object;I)Ljava/lang/Object;",
            )?,
            4,
            1,
        )
    }
}

impl XmlParse {
    pub(super) fn emit(
        &self,
        body: &[Part],
        pool: &mut Pool,
        code: &mut Code,
        h: &mut Helpers<'_>,
        locals: &[Type],
        max: &mut u16,
    ) -> Result<()> {
        let slot = u16::try_from(locals.len())?;
        *max = (*max).max(u16::try_from(locals.len() + 2)?);
        if let Some(doc) = &self.doc {
            doc.emit_raw(pool, code, h)?;
            if !body.is_empty() {
                code.local(0x3a, slot, 1, 0)?;
                let mut state = locals.to_vec();
                state.push(Type::Object(pool.class("java/lang/Object")?));
                render(pool, code, h, body, &state, max, Sink::Discard)?;
                code.local(0x19, slot, 0, 1)?;
            }
        } else {
            capture::trimmed(body, pool, code, h, locals, max)?;
        }
        if let Some(id) = &self.system_id {
            id.emit(pool, code, h)?;
        } else {
            code.op(&[0x01], 0, 1)?;
        }
        if let Some(filter) = &self.filter {
            filter.emit_raw(pool, code, h)?;
            code.indexed(0xc0, pool.class(FILTER)?, 1, 1)?;
            h.call(
                pool,
                code,
                "xmlFilter",
                "(Ljava/lang/Object;Ljava/lang/String;Lorg/xml/sax/XMLFilter;)Lorg/w3c/dom/Document;",
                3,
            )?;
        } else {
            h.call(
                pool,
                code,
                "xmlParse",
                "(Ljava/lang/Object;Ljava/lang/String;)Lorg/w3c/dom/Document;",
                2,
            )?;
        }
        code.local(0x3a, slot, 1, 0)?;
        for (key, scope) in self.var.iter().chain(&self.dom) {
            h.variable(
                pool,
                code,
                locals,
                key,
                Some(*scope),
                Some(&Value::Saved(slot)),
            )?;
        }
        Ok(())
    }
}

const FILTER: &str = "org/xml/sax/XMLFilter";
const SAX_SOURCE: &str = "javax/xml/transform/sax/SAXSource";

// Keep the supplied filter in the SAX pipeline. The identity transformer
// builds a DOM from the events the filter forwards to its content handler.
fn filtered(pool: &mut Pool, code: &mut Code) -> Result<()> {
    code.local(0x19, 2, 0, 1)?;
    code.indexed(
        0xb8,
        pool.member(
            10,
            "org/xml/sax/helpers/XMLReaderFactory",
            "createXMLReader",
            "()Lorg/xml/sax/XMLReader;",
        )?,
        0,
        1,
    )?;
    interface(
        code,
        pool.member(11, FILTER, "setParent", "(Lorg/xml/sax/XMLReader;)V")?,
        2,
        0,
    )?;
    code.indexed(0xbb, pool.class(DOM_RESULT)?, 0, 1)?;
    code.op(&[0x59], 1, 2)?;
    code.indexed(0xb7, pool.member(10, DOM_RESULT, "<init>", "()V")?, 1, 0)?;
    code.local(0x3a, 4, 1, 0)?;
    code.indexed(
        0xb8,
        pool.member(
            10,
            TF,
            "newInstance",
            "()Ljavax/xml/transform/TransformerFactory;",
        )?,
        0,
        1,
    )?;
    code.indexed(
        0xb6,
        pool.member(
            10,
            TF,
            "newTransformer",
            "()Ljavax/xml/transform/Transformer;",
        )?,
        1,
        1,
    )?;
    code.indexed(0xbb, pool.class(SAX_SOURCE)?, 0, 1)?;
    code.op(&[0x59], 1, 2)?;
    code.local(0x19, 2, 0, 1)?;
    code.local(0x19, 3, 0, 1)?;
    code.indexed(
        0xb7,
        pool.member(
            10,
            SAX_SOURCE,
            "<init>",
            "(Lorg/xml/sax/XMLReader;Lorg/xml/sax/InputSource;)V",
        )?,
        3,
        0,
    )?;
    code.local(0x19, 4, 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(
            10,
            TRANSFORMER,
            "transform",
            "(Ljavax/xml/transform/Source;Ljavax/xml/transform/Result;)V",
        )?,
        3,
        0,
    )?;
    code.local(0x19, 4, 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(10, DOM_RESULT, "getNode", "()Lorg/w3c/dom/Node;")?,
        1,
        1,
    )?;
    code.indexed(0xc0, pool.class("org/w3c/dom/Document")?, 1, 1)?;
    code.op(&[0xb0], 1, 0)
}

pub(super) fn parse(pool: &mut Pool, code: &mut Code, locals: &mut Vec<Type>) -> Result<()> {
    locals[0] = Type::Object(pool.class("java/lang/Object")?);
    let input = locals.len() as u16;
    if input == 3 {
        locals[2] = Type::Object(pool.class(FILTER)?);
    }
    reader(pool, code, locals)?;
    code.indexed(0xbb, pool.class(SOURCE)?, 0, 1)?;
    code.op(&[0x59, 0x2a], 1, 3)?;
    code.indexed(0xc0, pool.class(READER)?, 1, 1)?;
    code.indexed(
        0xb7,
        pool.member(10, SOURCE, "<init>", "(Ljava/io/Reader;)V")?,
        2,
        0,
    )?;
    code.local(0x3a, input, 1, 0)?;
    code.local(0x19, input, 0, 1)?;
    code.op(&[0x2b], 0, 1)?;
    locals.push(Type::Object(pool.class(SOURCE)?));
    code.indexed(
        0xb6,
        pool.member(10, SOURCE, "setSystemId", "(Ljava/lang/String;)V")?,
        2,
        0,
    )?;
    if input == 3 {
        code.local(0x19, 2, 0, 1)?;
        let mut pipeline = Code::default();
        filtered(pool, &mut pipeline)?;
        skip(code, 0xc6, locals, pipeline)?;
        locals.push(Type::Object(pool.class(DOM_RESULT)?));
    }
    code.indexed(
        0xb8,
        pool.member(
            10,
            FACTORY,
            "newInstance",
            "()Ljavax/xml/parsers/DocumentBuilderFactory;",
        )?,
        0,
        1,
    )?;
    code.op(&[0x59, 0x04], 1, 3)?;
    code.indexed(
        0xb6,
        pool.member(10, FACTORY, "setNamespaceAware", "(Z)V")?,
        2,
        0,
    )?;
    code.indexed(
        0xb6,
        pool.member(
            10,
            FACTORY,
            "newDocumentBuilder",
            "()Ljavax/xml/parsers/DocumentBuilder;",
        )?,
        1,
        1,
    )?;
    code.local(0x19, input, 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(
            10,
            BUILDER,
            "parse",
            "(Lorg/xml/sax/InputSource;)Lorg/w3c/dom/Document;",
        )?,
        2,
        1,
    )?;
    code.op(&[0xb0], 1, 0)
}

fn reader(pool: &mut Pool, code: &mut Code, locals: &[Type]) -> Result<()> {
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc1, pool.class(READER)?, 1, 1)?;
    let mut string = Code::default();
    let sr = "java/io/StringReader";
    string.indexed(0xbb, pool.class(sr)?, 0, 1)?;
    string.op(&[0x59, 0x2a], 1, 3)?;
    string.indexed(0xc0, pool.class("java/lang/String")?, 1, 1)?;
    string.indexed(
        0xb7,
        pool.member(10, sr, "<init>", "(Ljava/lang/String;)V")?,
        2,
        0,
    )?;
    string.op(&[0x4b], 1, 0)?;
    skip(code, 0x9a, locals, string)?;
    Ok(())
}

const TRANSFORMER: &str = "javax/xml/transform/Transformer";
const TF: &str = "javax/xml/transform/TransformerFactory";
const DOM_RESULT: &str = "javax/xml/transform/dom/DOMResult";
const STREAM_RESULT: &str = "javax/xml/transform/stream/StreamResult";
const WRITER: &str = "java/io/StringWriter";
const XML_SOURCE: &str = "javax/xml/transform/Source";
const XML_RESULT: &str = "javax/xml/transform/Result";

pub(crate) struct XmlTransform {
    pub var: Option<(String, Scope)>,
    pub result: Option<Value>,
    pub sheet: Value,
    pub sheet_id: Option<Value>,
    pub doc: Option<Value>,
    pub doc_id: Option<Value>,
}

pub(super) fn source(pool: &mut Pool, code: &mut Code, locals: &mut [Type]) -> Result<()> {
    locals[0] = Type::Object(pool.class("java/lang/Object")?);
    for (ty, ctor, sig) in [
        (XML_SOURCE, None, ""),
        (
            "org/w3c/dom/Node",
            Some("javax/xml/transform/dom/DOMSource"),
            "(Lorg/w3c/dom/Node;Ljava/lang/String;)V",
        ),
    ] {
        code.op(&[0x2a], 0, 1)?;
        code.indexed(0xc1, pool.class(ty)?, 1, 1)?;
        let mut branch = Code::default();
        if let Some(owner) = ctor {
            branch.indexed(0xbb, pool.class(owner)?, 0, 1)?;
            branch.op(&[0x59], 1, 2)?;
        }
        branch.op(&[0x2a], 0, 1)?;
        branch.indexed(0xc0, pool.class(ty)?, 1, 1)?;
        if let Some(owner) = ctor {
            branch.op(&[0x2b], 0, 1)?;
            branch.indexed(0xb7, pool.member(10, owner, "<init>", sig)?, 3, 0)?;
        }
        branch.op(&[0xb0], 1, 0)?;
        skip(code, 0x99, locals, branch)?;
    }
    reader(pool, code, locals)?;
    let stream = "javax/xml/transform/stream/StreamSource";
    code.indexed(0xbb, pool.class(stream)?, 0, 1)?;
    code.op(&[0x59, 0x2a], 1, 3)?;
    code.indexed(0xc0, pool.class(READER)?, 1, 1)?;
    code.op(&[0x2b], 0, 1)?;
    code.indexed(
        0xb7,
        pool.member(
            10,
            stream,
            "<init>",
            "(Ljava/io/Reader;Ljava/lang/String;)V",
        )?,
        3,
        0,
    )?;
    code.op(&[0xb0], 1, 0)
}

fn as_source(
    id: Option<&Value>,
    pool: &mut Pool,
    code: &mut Code,
    h: &mut Helpers<'_>,
) -> Result<()> {
    if let Some(id) = id {
        id.emit(pool, code, h)?
    } else {
        code.op(&[0x01], 0, 1)?
    }
    h.call(
        pool,
        code,
        "xmlSource",
        "(Ljava/lang/Object;Ljava/lang/String;)Ljavax/xml/transform/Source;",
        2,
    )
}

pub(super) fn parameter(
    name: &Value,
    value: Option<&Value>,
    body: &[Part],
    pool: &mut Pool,
    code: &mut Code,
    h: &mut Helpers<'_>,
    locals: &[Type],
    max: &mut u16,
) -> Result<()> {
    let slot = u16::try_from(locals.len())?;
    *max = (*max).max(u16::try_from(locals.len() + 2)?);
    name.emit(pool, code, h)?;
    code.local(0x3a, slot, 1, 0)?;
    let mut state = locals.to_vec();
    state.push(Type::Object(pool.class("java/lang/String")?));
    if let Some(value) = value {
        value.emit_raw(pool, code, h)?;
        if !body.is_empty() {
            code.local(0x3a, slot + 1, 1, 0)?;
            state.push(Type::Object(pool.class("java/lang/Object")?));
            render(pool, code, h, body, &state, max, Sink::Discard)?;
            code.local(0x19, slot + 1, 0, 1)?;
        }
    } else {
        capture::trimmed(body, pool, code, h, &state, max)?
    }
    code.local(0x3a, slot + 1, 1, 0)?;
    code.local(0x19, h.transformer.context("missing x:transform")?, 0, 1)?;
    code.local(0x19, slot, 0, 1)?;
    code.local(0x19, slot + 1, 0, 1)?;
    code.indexed(
        0xb6,
        pool.member(
            10,
            TRANSFORMER,
            "setParameter",
            "(Ljava/lang/String;Ljava/lang/Object;)V",
        )?,
        3,
        0,
    )
}

impl XmlTransform {
    pub(super) fn emit(
        &self,
        body: &[Part],
        pool: &mut Pool,
        code: &mut Code,
        h: &mut Helpers<'_>,
        locals: &[Type],
        max: &mut u16,
        sink: Sink,
    ) -> Result<()> {
        let slot = u16::try_from(locals.len())?;
        *max = (*max).max(u16::try_from(locals.len() + 3)?);
        code.indexed(
            0xb8,
            pool.member(
                10,
                TF,
                "newInstance",
                "()Ljavax/xml/transform/TransformerFactory;",
            )?,
            0,
            1,
        )?;
        self.sheet.emit_raw(pool, code, h)?;
        as_source(self.sheet_id.as_ref(), pool, code, h)?;
        code.indexed(
            0xb6,
            pool.member(
                10,
                TF,
                "newTransformer",
                "(Ljavax/xml/transform/Source;)Ljavax/xml/transform/Transformer;",
            )?,
            2,
            1,
        )?;
        code.local(0x3a, slot, 1, 0)?;
        let mut state = locals.to_vec();
        state.push(Type::Object(pool.class(TRANSFORMER)?));
        let outer = h.transformer.replace(slot);
        if let Some(doc) = &self.doc {
            doc.emit_raw(pool, code, h)?;
            code.local(0x3a, slot + 1, 1, 0)?;
            state.push(Type::Object(pool.class("java/lang/Object")?));
            render(pool, code, h, body, &state, max, Sink::Discard)?;
            code.local(0x19, slot + 1, 0, 1)?;
        } else {
            capture::trimmed(body, pool, code, h, &state, max)?
        }
        h.transformer = outer;
        as_source(self.doc_id.as_ref(), pool, code, h)?;
        code.local(0x3a, slot + 1, 1, 0)?;
        code.local(0x19, slot, 0, 1)?;
        code.local(0x19, slot + 1, 0, 1)?;
        if let Some(result) = &self.result {
            result.emit_raw(pool, code, h)?;
            code.indexed(0xc0, pool.class(XML_RESULT)?, 1, 1)?;
        } else {
            let dom = self.var.is_some();
            let ty = if dom { DOM_RESULT } else { WRITER };
            if !dom {
                code.indexed(0xbb, pool.class(STREAM_RESULT)?, 0, 1)?;
                code.op(&[0x59], 1, 2)?;
            }
            code.indexed(0xbb, pool.class(ty)?, 0, 1)?;
            code.op(&[0x59], 1, 2)?;
            code.indexed(0xb7, pool.member(10, ty, "<init>", "()V")?, 1, 0)?;
            code.op(&[0x59], 1, 2)?;
            code.local(0x3a, slot + 2, 1, 0)?;
            if !dom {
                code.indexed(
                    0xb7,
                    pool.member(10, STREAM_RESULT, "<init>", "(Ljava/io/Writer;)V")?,
                    2,
                    0,
                )?
            }
        }
        code.indexed(
            0xb6,
            pool.member(
                10,
                TRANSFORMER,
                "transform",
                "(Ljavax/xml/transform/Source;Ljavax/xml/transform/Result;)V",
            )?,
            3,
            0,
        )?;
        if let Some((name, scope)) = &self.var {
            code.local(0x19, slot + 2, 0, 1)?;
            code.indexed(
                0xb6,
                pool.member(10, DOM_RESULT, "getNode", "()Lorg/w3c/dom/Node;")?,
                1,
                1,
            )?;
            code.local(0x3a, slot + 2, 1, 0)?;
            h.variable(
                pool,
                code,
                locals,
                name,
                Some(*scope),
                Some(&Value::Saved(slot + 2)),
            )?;
        } else if self.result.is_none() {
            sink.load(code)?;
            code.local(0x19, slot + 2, 0, 1)?;
            code.indexed(
                0xb6,
                pool.member(10, WRITER, "toString", "()Ljava/lang/String;")?,
                1,
                1,
            )?;
            sink.write(pool, code)?;
        }
        Ok(())
    }
}

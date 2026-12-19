//! Bind REST resource calls to the same servlet ABI as other WAR endpoints.
use super::classfile::{Code, Pool, StackMap, VerificationType};
use super::servlet::{
    HTTP, REQ, RES, constructor, finish, finish_class, interface, literal, method,
};
use anyhow::Result;
use std::collections::BTreeMap;

mod entity;
mod parameter;
mod validation;
pub(crate) use parameter::Converter;
pub(crate) use validation::Validation;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Entity {
    Text,
    Bytes,
    JsonObject,
    JsonArray,
    JsonStructure,
    JsonValue,
}

impl Entity {
    pub(crate) fn from_descriptor(ty: &str) -> Option<Self> {
        Some(match ty {
            "Ljava/lang/String;" => Self::Text,
            "[B" => Self::Bytes,
            "Ljakarta/json/JsonObject;" => Self::JsonObject,
            "Ljakarta/json/JsonArray;" => Self::JsonArray,
            "Ljakarta/json/JsonStructure;" => Self::JsonStructure,
            "Ljakarta/json/JsonValue;" => Self::JsonValue,
            _ => return None,
        })
    }

    fn class(self) -> &'static str {
        match self {
            Self::Text => STRING,
            Self::Bytes => "[B",
            Self::JsonObject => "jakarta/json/JsonObject",
            Self::JsonArray => "jakarta/json/JsonArray",
            Self::JsonStructure => "jakarta/json/JsonStructure",
            Self::JsonValue => "jakarta/json/JsonValue",
        }
    }

    pub(crate) fn media(self) -> &'static str {
        match self {
            Self::Text => "text/plain;charset=UTF-8",
            Self::Bytes => "application/octet-stream",
            _ => "application/json",
        }
    }
}

pub(crate) struct Injection {
    pub owner: String,
    pub name: String,
    pub descriptor: String,
    pub binding: Binding,
}

pub(crate) struct Construction {
    pub class: String,
    pub descriptor: String,
    pub arguments: Vec<Binding>,
    pub members: Vec<Injection>,
}

impl Construction {
    pub(crate) fn uses_form(&self) -> bool {
        self.arguments.iter().any(Binding::uses_form)
            || self.members.iter().any(|member| member.binding.uses_form())
    }
}

pub(crate) enum Input {
    Bean(Box<Construction>),
    Body(Entity),
    Path,
    Query(String),
    Cookie(String),
    Form(String),
    Header(String),
}

pub(crate) struct Binding {
    pub input: Input,
    pub default: Option<String>,
    pub converter: Option<Converter>,
}

impl Binding {
    pub(crate) fn uses_form(&self) -> bool {
        match &self.input {
            Input::Bean(bean) => bean.uses_form(),
            Input::Form(_) => true,
            _ => false,
        }
    }
}

pub(crate) struct Endpoint {
    pub resource: Construction,
    pub name: String,
    pub descriptor: String,
    pub inputs: Vec<Binding>,
    pub validation: Validation,
    pub output: Option<Entity>,
    pub consumes: Vec<String>,
    pub media: String,
}

const STRING: &str = "java/lang/String";

fn status(pool: &mut Pool, code: &mut Code, status: u16) -> Result<()> {
    let [hi, lo] = status.to_be_bytes();
    code.op(&[0x2c, 0x11, hi, lo], 0, 2)?;
    interface(code, pool.member(11, RES, "setStatus", "(I)V")?, 2, 0)?;
    code.op(&[0xb1], 0, 0)
}

// All forward branches here skip a fixed-size straight-line block and merge
// with an empty operand stack. Keep the offset tied to the emitted block.
fn emit_if(
    code: &mut Code,
    locals: &[VerificationType],
    opcode: u8,
    pop: u16,
    emit: impl FnOnce(&mut Code) -> Result<()>,
) -> Result<()> {
    code.op(&[opcode, 0, 8], pop, 0)?;
    let jump = code.position();
    code.op(&[0xc8, 0, 0, 0, 0], 0, 0)?;
    code.add_frames(vec![StackMap {
        offset: code.position(),
        locals: locals.to_vec(),
        stack: vec![],
    }]);
    emit(code)?;
    code.patch_jump(jump, jump + 1, code.position())?;
    code.add_frames(vec![StackMap {
        offset: code.position(),
        locals: locals.to_vec(),
        stack: vec![],
    }]);
    Ok(())
}

pub(crate) fn servlet(
    name: &str,
    release: u16,
    trailing: bool,
    endpoints: &BTreeMap<&'static str, Vec<Endpoint>>,
) -> Result<Vec<u8>> {
    let mut pool = Pool::default();
    let mut methods = vec![constructor(&mut pool)?];
    let mut checks = validation::Checks::default();
    for (&verb, candidates) in endpoints {
        let mut code = Code::default();
        let mut locals = [name, REQ, RES]
            .into_iter()
            .map(|n| pool.class(n).map(VerificationType::Object))
            .collect::<Result<Vec<_>>>()?;
        let string = VerificationType::Object(pool.class(STRING)?);
        if trailing {
            code.op(&[0x2b], 0, 1)?;
            interface(
                &mut code,
                pool.member(11, REQ, "getPathInfo", "()Ljava/lang/String;")?,
                1,
                1,
            )?;
            code.local(0x3a, 3, 1, 0)?;
            locals.push(string);
            // A simple {id} consumes exactly one nonempty segment.
            code.local(0x19, 3, 0, 1)?;
            emit_if(&mut code, &locals, 0xc6, 1, |c| status(&mut pool, c, 404))?;
            code.local(0x19, 3, 0, 1)?;
            code.indexed(0xb6, pool.member(10, STRING, "length", "()I")?, 1, 1)?;
            code.op(&[0x04], 0, 1)?;
            emit_if(&mut code, &locals, 0xa4, 2, |c| status(&mut pool, c, 404))?;
            code.local(0x19, 3, 0, 1)?;
            code.op(&[0x10, b'/', 0x04], 0, 2)?;
            code.indexed(0xb6, pool.member(10, STRING, "indexOf", "(II)I")?, 3, 1)?;
            emit_if(&mut code, &locals, 0x9c, 1, |c| status(&mut pool, c, 404))?;
        }
        if let [endpoint] = candidates.as_slice() {
            entity::check_media(&mut pool, &mut code, &mut locals, &endpoint.consumes)?;
        }
        // Ask the actual request (including wrappers) for every Accept field.
        // A rejected request must not consume its entity or invoke the resource.
        literal(&mut pool, &mut code, ",")?;
        code.op(&[0x2b], 0, 1)?;
        literal(&mut pool, &mut code, "Accept")?;
        interface(
            &mut code,
            pool.member(
                11,
                REQ,
                "getHeaders",
                "(Ljava/lang/String;)Ljava/util/Enumeration;",
            )?,
            2,
            1,
        )?;
        code.indexed(
            0xb8,
            pool.member(
                10,
                "java/util/Collections",
                "list",
                "(Ljava/util/Enumeration;)Ljava/util/ArrayList;",
            )?,
            1,
            1,
        )?;
        code.indexed(
            0xb8,
            pool.member(
                10,
                STRING,
                "join",
                "(Ljava/lang/CharSequence;Ljava/lang/Iterable;)Ljava/lang/String;",
            )?,
            2,
            1,
        )?;
        let accept = locals.len() as u16;
        code.local(0x3a, accept, 1, 0)?;
        locals.push(string);
        let max_locals = if let [endpoint] = candidates.as_slice() {
            invoke(
                &mut pool,
                &mut code,
                &locals,
                accept,
                endpoint,
                name,
                &mut checks,
            )?
        } else {
            dispatch(
                &mut pool,
                &mut code,
                &mut locals,
                accept,
                candidates,
                name,
                &mut checks,
            )?
        };
        methods.push(method(verb, code, max_locals)?);
    }
    let fields = checks.finish(&mut methods)?;
    if fields.is_empty() {
        finish(pool, name, release, &methods)
    } else {
        finish_class(pool, name, HTTP, release, &fields, &methods)
    }
}

// Each branch returns from the servlet. Its entity and argument locals may be
// reused by the other branches, even when their Java types differ.
fn dispatch(
    pool: &mut Pool,
    code: &mut Code,
    locals: &mut Vec<VerificationType>,
    accept: u16,
    candidates: &[Endpoint],
    servlet: &str,
    checks: &mut validation::Checks,
) -> Result<u16> {
    use crate::wasm::archive_runtime::rest_media;
    let encoded = candidates
        .iter()
        .map(|e| rest_media::candidate(&e.consumes, &e.media))
        .collect::<Vec<_>>()
        .join("\n\n");
    let content = entity::request_text(
        pool,
        code,
        locals,
        "getContentType",
        "application/octet-stream",
    )?;
    code.local(0x19, content, 0, 1)?;
    code.local(0x19, accept, 0, 1)?;
    literal(pool, code, &encoded)?;
    code.indexed(
        0xb8,
        pool.member(
            10,
            "javawc/internal/ArchiveServletRequest",
            "selectResource",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)I",
        )?,
        3,
        1,
    )?;
    let index = locals.len() as u16;
    code.local(0x36, index, 1, 0)?;
    locals.push(VerificationType::Integer);
    code.local(0x15, index, 0, 1)?;
    code.indexed(0x13, pool.integer(rest_media::UNSUPPORTED)?, 0, 1)?;
    emit_if(code, locals, 0x9f, 2, |c| status(pool, c, 415))?;
    let mut max = locals.len() as u16;
    for (i, endpoint) in candidates.iter().enumerate() {
        code.local(0x15, index, 0, 1)?;
        code.indexed(0x13, pool.integer(i as i32)?, 0, 1)?;
        emit_if(code, locals, 0x9f, 2, |c| {
            max = max.max(invoke(pool, c, locals, accept, endpoint, servlet, checks)?);
            Ok(())
        })?;
    }
    status(pool, code, 406)?;
    Ok(max)
}

fn request_value(pool: &mut Pool, code: &mut Code, getter: &str, key: Option<&str>) -> Result<()> {
    code.op(&[0x2b], 0, 1)?;
    if let Some(key) = key {
        literal(pool, code, key)?;
    } else {
        code.op(&[0x01], 0, 1)?;
    }
    let method = pool.member(
        10,
        "javawc/internal/ArchiveServletRequest",
        getter,
        "(Ljakarta/servlet/http/HttpServletRequest;Ljava/lang/String;)Ljava/lang/String;",
    )?;
    code.indexed(0xb8, method, 2, 1)
}

// Resolve arguments before NEW so conversion handlers never see uninitialized
// objects. Leave the fully populated receiver on the stack for validation.
fn construct(
    pool: &mut Pool,
    code: &mut Code,
    locals: &mut Vec<VerificationType>,
    next: &mut u16,
    plan: &Construction,
) -> Result<()> {
    let class = &plan.class;
    let mut args = Vec::with_capacity(plan.arguments.len());
    for binding in &plan.arguments {
        args.push(argument(pool, code, locals, next, None, binding)?);
    }
    code.indexed(0xbb, pool.class(class)?, 0, 1)?;
    code.op(&[0x59], 1, 2)?;
    let mut width = 1;
    for arg in args {
        width += arg.load(code)?;
    }
    code.indexed(
        0xb7,
        pool.member(10, class, "<init>", &plan.descriptor)?,
        width,
        0,
    )?;
    if plan.members.is_empty() {
        return Ok(());
    }
    let slot = *next;
    *next += 1;
    code.local(0x3a, slot, 1, 0)?;
    locals.push(VerificationType::Object(pool.class(class)?));
    for member in &plan.members {
        // Conversion may branch or return an HTTP error. Keep the
        // operand stack empty until the value is ready to inject.
        let value = argument(pool, code, locals, next, None, &member.binding)?;
        code.local(0x19, slot, 0, 1)?;
        let width = value.load(code)?;
        let (opcode, tag) = if member.descriptor.starts_with('(') {
            (0xb6, 10)
        } else {
            (0xb5, 9)
        };
        let target = pool.member(tag, &member.owner, &member.name, &member.descriptor)?;
        code.indexed(opcode, target, 1 + width, 0)?;
    }
    code.local(0x19, slot, 0, 1)
}

fn argument(
    pool: &mut Pool,
    code: &mut Code,
    locals: &mut Vec<VerificationType>,
    next: &mut u16,
    body: Option<u16>,
    binding: &Binding,
) -> Result<parameter::Argument> {
    let input = &binding.input;
    match input {
        Input::Bean(bean) => {
            construct(pool, code, locals, next, bean)?;
            let slot = *next;
            *next += 1;
            code.local(0x3a, slot, 1, 0)?;
            locals.push(VerificationType::Object(pool.class(&bean.class)?));
            return Ok(parameter::Argument::reference(slot));
        }
        Input::Body(_) => {
            code.local(0x19, body.expect("entity read before binding"), 0, 1)?;
        }
        Input::Path => {
            code.local(0x19, 3, 0, 1)?;
            code.op(&[0x04], 0, 1)?;
            code.indexed(
                0xb6,
                pool.member(10, STRING, "substring", "(I)Ljava/lang/String;")?,
                2,
                1,
            )?;
        }
        Input::Query(key) => request_value(pool, code, "restQuery", Some(key))?,
        Input::Cookie(key) => request_value(pool, code, "restCookie", Some(key))?,
        Input::Form(key) => request_value(pool, code, "restForm", Some(key))?,
        Input::Header(key) => {
            let getter = "getHeader";
            code.op(&[0x2b], 0, 1)?;
            literal(pool, code, key)?;
            interface(
                code,
                pool.member(11, REQ, getter, "(Ljava/lang/String;)Ljava/lang/String;")?,
                2,
                1,
            )?;
        }
    }
    let slot = *next;
    *next += 1;
    code.local(0x3a, slot, 1, 0)?;
    locals.push(match input {
        Input::Body(kind) => VerificationType::Object(pool.class(kind.class())?),
        _ => VerificationType::Object(pool.class(STRING)?),
    });
    parameter::bind(pool, code, locals, next, slot, binding)
}

fn invoke(
    pool: &mut Pool,
    code: &mut Code,
    shared: &[VerificationType],
    accept: u16,
    endpoint: &Endpoint,
    servlet: &str,
    checks: &mut validation::Checks,
) -> Result<u16> {
    let mut locals = shared.to_vec();
    let string = VerificationType::Object(pool.class(STRING)?);
    code.local(0x19, accept, 0, 1)?;
    literal(pool, code, &endpoint.media)?;
    code.indexed(
        0xb8,
        pool.member(
            10,
            "javawc/internal/ArchiveServletRequest",
            "selectResponseMedia",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        )?,
        2,
        1,
    )?;
    let selected = locals.len() as u16;
    code.local(0x3a, selected, 1, 0)?;
    locals.push(string);
    code.local(0x19, selected, 0, 1)?;
    emit_if(code, &locals, 0xc6, 1, |c| status(pool, c, 406))?;
    if endpoint.resource.uses_form() || endpoint.inputs.iter().any(Binding::uses_form) {
        request_value(pool, code, "restForm", None)?;
        emit_if(code, &locals, 0xc6, 1, |c| status(pool, c, 400))?;
    }
    let body = entity::read(pool, code, &mut locals, &endpoint.inputs)?;
    let mut next = locals.len() as u16;
    let mut arguments = Vec::with_capacity(endpoint.inputs.len());
    for binding in &endpoint.inputs {
        arguments.push(argument(pool, code, &mut locals, &mut next, body, binding)?);
    }
    let class = &endpoint.resource.class;
    construct(pool, code, &mut locals, &mut next, &endpoint.resource)?;
    let validation = checks.bind(servlet, pool, code, &mut locals, &mut next, endpoint)?;
    if let Some(checks) = &validation {
        checks.before(pool, code, &locals, &endpoint.validation, &arguments)?;
    }
    let mut argument_slots = 0;
    for argument in arguments {
        argument_slots += argument.load(code)?;
    }
    code.indexed(
        0xb6,
        pool.member(10, class, &endpoint.name, &endpoint.descriptor)?,
        1 + argument_slots,
        endpoint.output.is_some() as u16,
    )?;
    if let Some(output) = endpoint.output {
        let slot = next;
        next += 1;
        code.local(0x3a, slot, 1, 0)?;
        locals.push(VerificationType::Object(pool.class(output.class())?));
        if endpoint.validation.result
            && let Some(checks) = &validation
        {
            checks.after(pool, code, &locals, slot)?;
        }
        code.local(0x19, slot, 0, 1)?;
        emit_if(code, &locals, 0xc6, 1, |c| status(pool, c, 204))?;
        code.op(&[0x2c], 0, 1)?;
        code.local(0x19, selected, 0, 1)?;
        interface(
            code,
            pool.member(11, RES, "setContentType", "(Ljava/lang/String;)V")?,
            2,
            0,
        )?;
        entity::write(pool, code, slot, output)?;
        code.op(&[0xb1], 0, 0)?;
    } else {
        status(pool, code, 204)?;
    }
    Ok(next)
}

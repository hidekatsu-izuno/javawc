//! Stored EL lambdas retain lexical arguments. The JSP invocation supplies
//! the request and live scopes, so keeping a function in a session does not
//! implicitly keep an old request alive.
use super::super::servlet::finish_class;
use super::{
    Code, Helpers, Member, Pool, Value, VerificationType as Type, functions, logical::Input,
};
use crate::java::classfile::{FINAL, PRIVATE, PUBLIC, STATIC, SYNTHETIC};
use anyhow::{Result, ensure};

const BASE: &str = "jakarta/el/LambdaExpression";
pub(super) const CONTEXT: &str = "javawc/pages/InvocationContext";
const VIEW: &str = "(Ljakarta/el/ELContext;)Ljavawc/pages/InvocationContext;";
const FUNCTION: &str = "(Ljava/lang/Object;)Ljakarta/el/LambdaExpression;";
const CTOR: &str =
    "(Ljakarta/servlet/http/HttpServletRequest;Ljavawc/pages/PageScope;Ljava/lang/Object;)V";
const INVOKE: &str = "(Ljakarta/el/ELContext;[Ljava/lang/Object;)Ljava/lang/Object;";
const OBJ: &str = "Ljava/lang/Object;";
const REQUEST: &str = "Ljakarta/servlet/http/HttpServletRequest;";
const SCOPE: &str = "Ljavawc/pages/PageScope;";
const FIELDS: [(&str, &str); 3] = [("request", REQUEST), ("scope", SCOPE), ("pageContext", OBJ)];

pub(super) fn member(
    name: &str,
    descriptor: &str,
    access: u16,
    body: Option<(Code, u16)>,
) -> Result<Member> {
    Ok(Member {
        name: name.into(),
        descriptor: descriptor.into(),
        access,
        body: body
            .map(|(code, n)| code.body(n, vec![], vec![]))
            .transpose()?,
        annotations: Default::default(),
        exceptions: vec![],
        parameters: vec![],
        signature: None,
    })
}

pub(super) fn context(release: u16) -> Result<Vec<u8>> {
    let mut pool = Pool::default();
    let parent = "jakarta/el/ELContext";
    let mut code = Code::default();
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xb7, pool.member(10, parent, "<init>", "()V")?, 1, 0)?;
    let mut fields = vec![];
    for (i, (name, desc)) in FIELDS.iter().enumerate() {
        fields.push(member(name, desc, FINAL, None)?);
        code.op(&[0x2a, 0x2b + i as u8], 0, 2)?;
        code.indexed(0xb5, pool.member(9, CONTEXT, name, desc)?, 2, 0)?;
    }
    code.op(&[0xb1], 0, 0)?;
    let mut methods = vec![member("<init>", CTOR, PUBLIC, Some((code, 4)))?];
    for ty in ["ELResolver", "FunctionMapper", "VariableMapper"] {
        let mut code = Code::default();
        code.op(&[0x01], 0, 1)?;
        code.op(&[0xb0], 1, 0)?;
        methods.push(member(
            &format!("get{ty}"),
            &format!("()Ljakarta/el/{ty};"),
            PUBLIC,
            Some((code, 1)),
        )?);
    }
    // Direct Java calls may provide a different ELContext (or none).
    // Supply an empty JSP view to argument-only bodies in that case.
    let mut view = Code::default();
    view.op(&[0x2a], 0, 1)?;
    view.indexed(0xc1, pool.class(CONTEXT)?, 1, 1)?;
    let mut existing = Code::default();
    existing.op(&[0x2a], 0, 1)?;
    existing.indexed(0xc0, pool.class(CONTEXT)?, 1, 1)?;
    existing.op(&[0xb0], 1, 0)?;
    functions::skip(
        &mut view,
        0x99,
        &[Type::Object(pool.class(parent)?)],
        existing,
    )?;
    view.indexed(0xbb, pool.class(CONTEXT)?, 0, 1)?;
    view.op(&[0x59, 0x01, 0x01, 0x01], 1, 5)?;
    view.indexed(0xb7, pool.member(10, CONTEXT, "<init>", CTOR)?, 4, 0)?;
    view.op(&[0xb0], 1, 0)?;
    methods.push(member("view", VIEW, STATIC, Some((view, 1)))?);
    let mut check = Code::default();
    check.op(&[0x2a], 0, 1)?;
    check.indexed(0xc1, pool.class(BASE)?, 1, 1)?;
    let mut error = Code::default();
    let exception = "jakarta/el/ELException";
    error.indexed(0xbb, pool.class(exception)?, 0, 1)?;
    error.op(&[0x59], 1, 2)?;
    error.indexed(0xb7, pool.member(10, exception, "<init>", "()V")?, 1, 0)?;
    error.op(&[0xbf], 1, 0)?;
    functions::skip(
        &mut check,
        0x9a,
        &[Type::Object(pool.class("java/lang/Object")?)],
        error,
    )?;
    check.op(&[0x2a], 0, 1)?;
    check.indexed(0xc0, pool.class(BASE)?, 1, 1)?;
    check.op(&[0xb0], 1, 0)?;
    methods.push(member("function", FUNCTION, STATIC, Some((check, 1)))?);
    finish_class(pool, CONTEXT, parent, release, &fields, &methods)
}

impl Helpers<'_> {
    pub(super) fn init_invocation(
        &mut self,
        pool: &mut Pool,
        code: &mut Code,
        locals: &mut Vec<Type>,
    ) -> Result<()> {
        let id = pool.class(CONTEXT)?;
        let slot = u16::try_from(locals.len())?;
        self.invocation = Some(slot);
        locals.push(Type::Object(id));
        code.indexed(0xbb, id, 0, 1)?;
        code.op(&[0x59, 0x2b], 1, 3)?;
        self.load_page_map(pool, code)?;
        self.load_page_context(code)?;
        code.indexed(0xb7, pool.member(10, CONTEXT, "<init>", CTOR)?, 4, 0)?;
        code.local(0x3a, slot, 1, 0)
    }

    pub(super) fn call_value(
        &mut self,
        pool: &mut Pool,
        code: &mut Code,
        function: &Value,
        args: &[Value],
    ) -> Result<()> {
        function.emit_raw(pool, code, self)?;
        code.indexed(0xb8, pool.member(10, CONTEXT, "function", FUNCTION)?, 1, 1)?;
        self.load_input(
            code,
            self.invocation.expect("JSP invocation context"),
            false,
        )?;
        if self.captures.is_some() {
            code.indexed(0xc0, pool.class(CONTEXT)?, 1, 1)?;
        }
        code.indexed(0x13, pool.integer(i32::try_from(args.len())?)?, 0, 1)?;
        code.indexed(0xbd, pool.class("java/lang/Object")?, 1, 1)?;
        for (i, arg) in args.iter().enumerate() {
            code.op(&[0x59], 1, 2)?;
            code.indexed(0x13, pool.integer(i32::try_from(i)?)?, 0, 1)?;
            arg.emit_raw(pool, code, self)?;
            code.op(&[0x53], 3, 0)?;
        }
        code.indexed(0xb6, pool.member(10, BASE, "invoke", INVOKE)?, 3, 1)
    }
}

// A class per escaping expression allows the normal EL invoke signature to
// dispatch directly to a translated body. All invocations share the code.
impl Helpers<'_> {
    pub(super) fn closure(
        &mut self,
        pool: &mut Pool,
        caller: &mut Code,
        base: usize,
        arity: usize,
        expr: &Value,
    ) -> Result<()> {
        ensure!(arity <= 253, "too many EL lambda parameters");
        let previous = self
            .captures
            .replace((base..base + arity).map(Input::Argument).collect());
        let mut body = Code::default();
        expr.emit_raw(pool, &mut body, self)?;
        body.op(&[0xb0], 1, 0)?;
        let inputs = std::mem::replace(&mut self.captures, previous).unwrap();
        let name = format!("{}$Lambda{}", self.name, self.methods.len());
        let target = format!("lambda{}", self.methods.len());
        let mut desc = format!("({REQUEST}");
        let mut captures = vec![];
        for (i, input) in inputs.iter().copied().enumerate() {
            let ty = if matches!(input, Input::Page(_, true)) {
                "I"
            } else {
                OBJ
            };
            desc.push_str(ty);
            if i >= arity && self.context_field(input).is_none() {
                captures.push((i, input, ty));
            }
        }
        desc.push_str(")Ljava/lang/Object;");
        self.methods.push(member(
            &target,
            &desc,
            FINAL | SYNTHETIC,
            Some((body, inputs.len() as u16 + 2)),
        )?);

        let mut cp = Pool::default();
        let mut init = Code::default();
        init.op(&[0x2a, 0x01, 0x01], 0, 3)?;
        init.indexed(
            0xb7,
            cp.member(
                10,
                BASE,
                "<init>",
                "(Ljava/util/List;Ljakarta/el/ValueExpression;)V",
            )?,
            3,
            0,
        )?;
        let owner = format!("L{};", self.name);
        let mut ctor = format!("({owner}");
        let mut fields = vec![member("owner", &owner, PRIVATE | FINAL, None)?];
        let servlet = cp.member(9, &name, "owner", &owner)?;
        init.op(&[0x2a, 0x2b], 0, 2)?;
        init.indexed(0xb5, servlet, 2, 0)?;
        caller.indexed(0xbb, pool.class(&name)?, 0, 1)?;
        caller.op(&[0x59, 0x2a], 1, 3)?;
        for (j, &(i, input, ty)) in captures.iter().enumerate() {
            let field = format!("v{i}");
            ctor.push_str(ty);
            fields.push(member(&field, ty, PRIVATE | FINAL, None)?);
            init.op(&[0x2a], 0, 1)?;
            init.local(if ty == "I" { 0x15 } else { 0x19 }, j as u16 + 2, 0, 1)?;
            init.indexed(0xb5, cp.member(9, &name, &field, ty)?, 2, 0)?;
            self.load_captured(caller, input)?;
        }
        init.op(&[0xb1], 0, 0)?;
        ctor.push_str(")V");
        let count = captures.len() as u16 + 2;
        caller.indexed(0xb7, pool.member(10, &name, "<init>", &ctor)?, count, 0)?;

        let mut invoke = Code::default();
        if arity != 0 {
            invoke.op(&[0x2c], 0, 1)?;
            invoke.op(&[0xbe], 1, 1)?;
            invoke.indexed(0x13, cp.integer(arity as i32)?, 0, 1)?;
            let error = "jakarta/el/ELException";
            let mut missing = Code::default();
            missing.indexed(0xbb, cp.class(error)?, 0, 1)?;
            missing.op(&[0x59], 1, 2)?;
            missing.indexed(0xb7, cp.member(10, error, "<init>", "()V")?, 1, 0)?;
            missing.op(&[0xbf], 1, 0)?;
            let locals = [
                Type::Object(cp.class(&name)?),
                Type::Object(cp.class("jakarta/el/ELContext")?),
                Type::Object(cp.class("[Ljava/lang/Object;")?),
            ];
            let offset = i16::try_from(3 + missing.position())?.to_be_bytes();
            invoke.op(&[0xa2, offset[0], offset[1]], 2, 0)?;
            invoke.append(missing)?;
            super::frame(&mut invoke, &locals);
        }
        invoke.op(&[0x2b], 0, 1)?;
        invoke.indexed(0xb8, cp.member(10, CONTEXT, "view", VIEW)?, 1, 1)?;
        invoke.op(&[0x4e], 1, 0)?;
        invoke.op(&[0x2a], 0, 1)?;
        invoke.indexed(0xb4, servlet, 1, 1)?;
        invoke.op(&[0x2d], 0, 1)?;
        invoke.indexed(0xb4, cp.member(9, CONTEXT, "request", REQUEST)?, 1, 1)?;
        for (i, input) in inputs.iter().copied().enumerate() {
            if i < arity {
                invoke.op(&[0x2c], 0, 1)?;
                invoke.indexed(0x13, cp.integer(i as i32)?, 0, 1)?;
                invoke.op(&[0x32], 2, 1)?;
            } else if let Some(field) = self.context_field(input) {
                invoke.op(&[0x2d], 0, 1)?;
                if let Some((field, ty)) = field {
                    invoke.indexed(0xb4, cp.member(9, CONTEXT, field, ty)?, 1, 1)?;
                }
            } else {
                invoke.op(&[0x2a], 0, 1)?;
                let ty = if matches!(input, Input::Page(_, true)) {
                    "I"
                } else {
                    OBJ
                };
                invoke.indexed(0xb4, cp.member(9, &name, &format!("v{i}"), ty)?, 1, 1)?;
            }
        }
        invoke.indexed(
            0xb6,
            cp.member(10, self.name, &target, &desc)?,
            inputs.len() as u16 + 2,
            1,
        )?;
        invoke.op(&[0xb0], 1, 0)?;
        let methods = [
            member("<init>", &ctor, PUBLIC, Some((init, count)))?,
            member("invoke", INVOKE, PUBLIC, Some((invoke, 4)))?,
        ];
        let bytes = finish_class(cp, &name, BASE, self.release, &fields, &methods)?;
        self.generated.insert(name, bytes);
        Ok(())
    }

    fn context_field(&self, input: Input) -> Option<Option<(&'static str, &'static str)>> {
        let Input::Page(slot, false) = input else {
            return None;
        };
        if Some(slot) == self.invocation {
            return Some(None);
        }
        let scope = self.page_map?;
        if slot == scope {
            Some(Some(FIELDS[1]))
        } else if slot == scope + 1 {
            Some(Some(FIELDS[2]))
        } else {
            None
        }
    }
}

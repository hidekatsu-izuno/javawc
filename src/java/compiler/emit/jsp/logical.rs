//! Keep branches out of the caller's operand stack (e.g. between JSTL arguments).
use super::{Code, Helpers, Member, Pool, REQ, Value, VerificationType, frame, jump};
use crate::java::classfile::PRIVATE;
use anyhow::{Result, ensure};

impl Value {
    pub(super) fn test(
        &self,
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
    ) -> Result<()> {
        if let Self::XPath(path) = self {
            path.emit(pool, code, helpers)?;
            code.indexed(0xc0, pool.class("java/lang/Boolean")?, 1, 1)?;
            return code.indexed(
                0xb6,
                pool.member(10, "java/lang/Boolean", "booleanValue", "()Z")?,
                1,
                1,
            );
        }
        if let Self::Compare(op, left, right) = self {
            return op.emit(pool, code, helpers, left, right);
        }
        if let Self::Boolean(value) = self {
            return code.op(&[if *value { 0x04 } else { 0x03 }], 0, 1);
        }
        if let Self::Empty { value, negate } = self {
            if value.object_property() {
                if matches!(value.as_ref(), Self::Cookies) {
                    super::cookies::request_array(pool, code)?;
                } else {
                    value.emit_property(pool, code, helpers)?;
                }
                code.indexed(
                    0xb8,
                    pool.member(10, "javawc/internal/ElEval", "evalEmpty", "(Ljava/lang/Object;)Z")?,
                    1,
                    1,
                )?;
            } else {
                value.emit(pool, code, helpers)?;
                code.indexed(
                    0xb6,
                    pool.member(10, "java/lang/String", "isEmpty", "()Z")?,
                    1,
                    1,
                )?;
            }
            if *negate {
                code.op(&[0x04], 0, 1)?;
                code.op(&[0x82], 2, 1)?;
            }
            return Ok(());
        }
        self.emit(pool, code, helpers)?;
        code.indexed(
            0xb8,
            pool.member(
                10,
                "java/lang/Boolean",
                "parseBoolean",
                "(Ljava/lang/String;)Z",
            )?,
            1,
            1,
        )
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Input {
    Page(u16, bool),
    Argument(usize),
}

impl Helpers<'_> {
    // Capture only local loads. Property access and function calls must stay
    // inside the selected branch, including for nested conditional expressions.
    pub(super) fn load_input(&mut self, code: &mut Code, slot: u16, integer: bool) -> Result<()> {
        self.load_captured(code, Input::Page(slot, integer))
    }

    pub(super) fn load_captured(&mut self, code: &mut Code, key: Input) -> Result<()> {
        let integer = matches!(key, Input::Page(_, true));
        let local = if let Some(inputs) = &mut self.captures {
            let index = inputs.iter().position(|v| *v == key).unwrap_or_else(|| {
                inputs.push(key);
                inputs.len() - 1
            });
            ensure!(index < 253, "too many locals in EL condition");
            2 + index as u16
        } else if let Input::Page(slot, _) = key {
            slot
        } else {
            anyhow::bail!("EL parameter outside its lambda")
        };
        code.local(if integer { 0x15 } else { 0x19 }, local, 0, 1)
    }

    pub(super) fn select(
        &mut self,
        pool: &mut Pool,
        caller: &mut Code,
        test: &Value,
        yes: &Value,
        no: &Value,
    ) -> Result<()> {
        let outer = self.captures.replace(vec![]);
        let mut body = Code::default();
        test.test(pool, &mut body, self)?;
        let mut branch = |value: &Value| -> Result<Code> {
            let mut code = Code::default();
            value.emit_raw(pool, &mut code, self)?;
            code.op(&[0xb0], 1, 0)?;
            Ok(code)
        };
        let yes = branch(yes)?;
        let no = branch(no)?;
        let inputs = std::mem::replace(&mut self.captures, outer).unwrap();

        self.branch_method(
            pool,
            caller,
            inputs,
            &[],
            ")Ljava/lang/Object;",
            |body, locals| {
                body.op(&[0x9a, 0, 8], 1, 0)?;
                let miss = jump(body)?;
                frame(body, locals);
                body.append(yes)?;
                body.patch_jump(miss, miss + 1, body.position())?;
                frame(body, locals);
                body.append(no)?;
                Ok(())
            },
            body,
        )
    }

    // Evaluate a nullable receiver once and keep the right operand lazy.
    pub(super) fn when_present(
        &mut self,
        pool: &mut Pool,
        code: &mut Code,
        left: &Value,
        right: &Value,
        boolean: bool,
        apply: impl FnOnce(&mut Self, &mut Pool, &mut Code) -> Result<()>,
    ) -> Result<()> {
        let outer = self.captures.replace(vec![]);
        let mut body = Code::default();
        left.emit_raw(pool, &mut body, self)?;
        let mut rhs = Code::default();
        right.emit_raw(pool, &mut rhs, self)?;

        let inputs = std::mem::replace(&mut self.captures, outer).unwrap();
        let mut matched = Code::default();
        matched.local(0x19, inputs.len() as u16 + 2, 0, 1)?;
        matched.append(rhs)?;
        apply(self, pool, &mut matched)?;
        matched.op(&[if boolean { 0xac } else { 0xb0 }], 1, 0)?;
        let object = VerificationType::Object(pool.class("java/lang/Object")?);
        self.branch_method(
            pool,
            code,
            inputs,
            &[],
            if boolean { ")Z" } else { ")Ljava/lang/Object;" },
            |body, locals| {
                let slot = locals.len() as u16;
                locals.push(object);
                body.op(&[0x59], 1, 2)?;
                body.local(0x3a, slot, 1, 0)?;
                body.op(&[0xc7, 0, 5], 1, 0)?;
                body.op(
                    if boolean {
                        &[0x03, 0xac]
                    } else {
                        &[0x01, 0xb0]
                    },
                    0,
                    0,
                )?;
                frame(body, locals);
                body.append(matched)
            },
            body,
        )
    }

    // A directly invoked lambda needs no EL environment or object. Declare
    // arguments first (including unused ones), then capture any outer inputs
    // referenced by the body, including references inside nested branches.
    pub(super) fn invoke_lambda(
        &mut self,
        pool: &mut Pool,
        caller: &mut Code,
        base: usize,
        args: &[Value],
        expr: &super::LambdaBody,
    ) -> Result<()> {
        ensure!(args.len() <= 253, "too many EL lambda arguments");
        let outer = self
            .captures
            .replace((base..base + args.len()).map(Input::Argument).collect());
        let mut body = Code::default();
        match expr {
            super::LambdaBody::Expression(value) => {
                value.emit_raw(pool, &mut body, self)?;
                body.op(&[0xb0], 1, 0)?;
            }
            // Missing arguments fail only when this call is reached. The
            // caller evaluates every supplied argument before entering here.
            super::LambdaBody::MissingArgument(name) => {
                let error = "jakarta/el/ELException";
                body.indexed(0xbb, pool.class(error)?, 0, 1)?;
                body.op(&[0x59], 1, 2)?;
                super::literal(pool, &mut body, &format!("Missing lambda argument: {name}"))?;
                body.indexed(
                    0xb7,
                    pool.member(10, error, "<init>", "(Ljava/lang/String;)V")?,
                    2,
                    0,
                )?;
                body.op(&[0xbf], 1, 0)?;
            }
        }
        let inputs = std::mem::replace(&mut self.captures, outer).unwrap();
        self.branch_method(
            pool,
            caller,
            inputs,
            args,
            ")Ljava/lang/Object;",
            |_, _| Ok(()),
            body,
        )
    }

    fn branch_method(
        &mut self,
        pool: &mut Pool,
        caller: &mut Code,
        inputs: Vec<Input>,
        args: &[Value],
        result: &str,
        finish: impl FnOnce(&mut Code, &mut Vec<VerificationType>) -> Result<()>,
        mut body: Code,
    ) -> Result<()> {
        let mut descriptor = format!("(L{REQ};");
        let mut locals = vec![
            VerificationType::Object(pool.class(self.name)?),
            VerificationType::Object(pool.class(REQ)?),
        ];
        caller.op(&[0x2a, 0x2b], 0, 2)?;
        for (i, input) in inputs.into_iter().enumerate() {
            if let Some(arg) = args.get(i) {
                arg.emit_raw(pool, caller, self)?;
            } else {
                self.load_captured(caller, input)?;
            }
            if matches!(input, Input::Page(_, true)) {
                descriptor.push('I');
                locals.push(VerificationType::Integer);
            } else {
                descriptor.push_str("Ljava/lang/Object;");
                locals.push(VerificationType::Object(pool.class("java/lang/Object")?));
            }
        }
        descriptor.push_str(result);
        let count = locals.len() as u16;
        finish(&mut body, &mut locals)?;
        let name = format!("select{}", self.methods.len());

        caller.indexed(
            0xb7,
            pool.member(10, self.name, &name, &descriptor)?,
            count,
            1,
        )?;
        self.methods.push(Member {
            name,
            descriptor,
            access: PRIVATE,
            body: Some(body.body(locals.len() as u16, vec![], vec![])?),
            annotations: Default::default(),
            exceptions: vec![],
            parameters: vec![],
            signature: None,
        });
        Ok(())
    }
}

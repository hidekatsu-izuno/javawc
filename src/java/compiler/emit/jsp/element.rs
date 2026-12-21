//! Build a complete start tag before writing it. A failing attribute
//! expression must not leak a partial tag to a surrounding c:catch.
use super::*;

pub(crate) struct Element {
    pub name: Value,
    pub attrs: Vec<ElementAttribute>,
    pub body: Option<Vec<Part>>,
}

pub(crate) struct ElementAttribute {
    pub name: String,
    pub value: Option<Value>,
    pub body: Vec<Part>,
    pub omit: Option<Value>,
}

impl Element {
    pub(crate) fn attribute_order(&self) -> Vec<usize> {
        // Match the reference's HashMap iteration for dynamic attributes.
        let capacity = (self.attrs.len() * 4)
            .div_ceil(3)
            .next_power_of_two()
            .max(16);
        let mut indices: Vec<_> = (0..self.attrs.len()).collect();
        indices.sort_by_key(|&i| {
            let attr = &self.attrs[i];
            let hash = attr
                .name
                .encode_utf16()
                .fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(c.into()));
            ((hash ^ (hash >> 16)) as usize) & (capacity - 1)
        });
        indices
    }

    pub(crate) fn static_attributes(&self) -> Option<String> {
        let mut text = String::new();
        for i in self.attribute_order() {
            let attr = &self.attrs[i];
            if attr.omit.is_some() {
                return None;
            }
            let value = match (&attr.value, attr.body.as_slice()) {
                (Some(Value::Literal(value)), _) | (None, [Part::Text(value)]) => value.as_str(),
                (None, []) => "",
                _ => return None,
            };
            text.push(' ');
            text.push_str(&attr.name);
            text.push_str("=\"");
            text.push_str(value);
            text.push('"');
        }
        Some(text)
    }

    pub(super) fn emit(
        &self,
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
        locals: &[VerificationType],
        max_locals: &mut u16,
        sink: Sink,
    ) -> Result<bool> {
        let mut state = locals.to_vec();
        let mut attrs = Vec::new();
        for attr in &self.attrs {
            // Named bodies run in source order, even if omitted later.
            let saved = if attr.value.is_none() {
                capture::rendered(&attr.body, pool, code, helpers, &state, max_locals)?;
                let slot = u16::try_from(state.len())?;
                code.local(0x3a, slot, 1, 0)?;
                state.push(VerificationType::Object(pool.class("java/lang/String")?));
                Some(slot)
            } else {
                None
            };
            attrs.push((attr, saved));
        }
        let builder = "java/lang/StringBuilder";
        let class = pool.class(builder)?;
        let slot = u16::try_from(state.len())?;
        state.push(VerificationType::Object(class));
        *max_locals = (*max_locals).max(u16::try_from(state.len())?);
        code.indexed(0xbb, class, 0, 1)?;
        code.op(&[0x59], 1, 2)?;
        literal(pool, code, "<")?;
        code.indexed(
            0xb7,
            pool.member(10, builder, "<init>", "(Ljava/lang/String;)V")?,
            2,
            0,
        )?;
        code.local(0x3a, slot, 1, 0)?;
        let buffer = Sink::Buffer(slot);
        buffer.load(code)?;
        self.name.emit(pool, code, helpers)?;
        buffer.write(pool, code)?;
        for i in self.attribute_order() {
            let (attr, saved) = attrs[i];
            let skip = if let Some(test) = &attr.omit {
                test.test(pool, code, helpers)?;
                code.op(&[0x99, 0, 8], 1, 0)?;
                let skip = jump(code)?;
                frame(code, &state);
                Some(skip)
            } else {
                None
            };
            buffer.load(code)?;
            literal(pool, code, &format!(" {}=\"", attr.name))?;
            buffer.write(pool, code)?;
            buffer.load(code)?;
            if let Some(value) = &attr.value {
                value.emit_or(pool, code, helpers, Some(&Value::Literal("null".into())))?;
            } else {
                code.local(0x19, saved.unwrap(), 0, 1)?;
            }
            buffer.write(pool, code)?;
            buffer.load(code)?;
            literal(pool, code, "\"")?;
            buffer.write(pool, code)?;
            if let Some(skip) = skip {
                code.patch_jump(skip, skip + 1, code.position())?;
                frame(code, &state);
            }
        }
        buffer.load(code)?;
        literal(pool, code, if self.body.is_some() { ">" } else { "/>" })?;
        buffer.write(pool, code)?;
        sink.load(code)?;
        buffer.load(code)?;
        code.indexed(
            0xb6,
            pool.member(10, builder, "toString", "()Ljava/lang/String;")?,
            1,
            1,
        )?;
        sink.write(pool, code)?;
        if let Some(body) = &self.body {
            if !render(pool, code, helpers, body, locals, max_locals, sink)? {
                return Ok(false);
            }
            // The body may have changed the name expression's inputs.
            self.name.emit(pool, code, helpers)?;
            code.local(0x3a, slot, 1, 0)?;
            sink.load(code)?;
            literal(pool, code, "</")?;
            sink.write(pool, code)?;
            sink.load(code)?;
            code.local(0x19, slot, 0, 1)?;
            sink.write(pool, code)?;
            sink.load(code)?;
            literal(pool, code, ">")?;
            sink.write(pool, code)?;
        }
        Ok(true)
    }
}

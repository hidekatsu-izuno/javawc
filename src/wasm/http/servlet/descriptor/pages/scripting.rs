//! Only pages containing Java source need the compiler class path. Compile
//! all such pages together and link the page-specific superclass into the WAR.
use super::{BinaryArchive, Page, Part};
use crate::java::compiler::{
    classpath::ClassPath,
    emit::{self, SourceFile},
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    io::{Read, Seek},
};

#[derive(Default)]
pub(super) struct Scripts {
    pub disabled: bool,
    pub imports: Vec<String>,
    declarations: String,
    blocks: Vec<String>,
    parameters: Vec<String>,
}

impl Page<'_> {
    pub(super) fn script(&mut self, kind: &str, body: &str) -> Result<()> {
        ensure!(
            !self.scripts.disabled && self.tag_file.is_none(),
            "JSP scripting disabled"
        );
        ensure!(
            self.open.is_empty(),
            "unsupported JSP scripting inside a tag"
        );
        if kind == "declaration" {
            self.scripts.declarations.push_str(body);
            self.scripts.declarations.push('\n');
            return Ok(());
        }
        self.custom_tags = true;
        // Keep Java local variables and control flow live across template text.
        let start = self.parts.iter().rposition(|p| !matches!(p, Part::Text(_)));
        if let Some(i) = start
            && let Part::Script(id, _) = self.parts[i]
        {
            let block = &mut self.scripts.blocks[id];
            for part in self.parts.drain(i + 1..) {
                let Part::Text(text) = part else {
                    unreachable!()
                };
                block.push_str("out.write(\"");
                for ch in text.chars() {
                    match ch {
                        '\n' => block.push_str("\\n"),
                        '\r' => block.push_str("\\r"),
                        '\\' | '"' => {
                            block.push('\\');
                            block.push(ch);
                        }
                        _ => block.push(ch),
                    }
                }
                block.push_str("\");\n");
            }
        } else {
            // Java locals retain the original object even if a later action
            // replaces or removes its page attribute.
            let mut parameters = String::new();
            let mut beans = vec![];
            for part in &self.parts {
                if let Part::UseBean(name, _, _, ty, _) = part {
                    parameters.push_str(&format!(", {} {name}", ty.replace('/', ".")));
                    beans.push((name.clone(), ty.clone()));
                }
            }
            ensure!(beans.len() <= 250, "too many JSP bean parameters");
            self.scripts.parameters.push(parameters);
            self.parts
                .push(Part::Script(self.scripts.blocks.len(), beans));
            self.scripts.blocks.push(String::new());
        }
        let block = self.scripts.blocks.last_mut().unwrap();
        if kind == "expression" {
            block.push_str("out.print(");
            block.push_str(body);
            block.push_str("\n);\n");
        } else {
            block.push_str(body);
            block.push('\n');
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Sources(Vec<(String, String, Vec<u16>)>);
impl Sources {
    pub(super) fn add(
        &mut self,
        page: &str,
        path: &str,
        scripts: Scripts,
        session: bool,
    ) -> Option<String> {
        if scripts.declarations.is_empty() && scripts.blocks.is_empty() {
            return None;
        }
        let parent = format!("{page}Scripts");
        let name = parent.rsplit('/').next().unwrap();
        let mut text = String::from(
            "package javawc.pages;\nimport jakarta.servlet.*;\nimport jakarta.servlet.http.*;\nimport jakarta.servlet.jsp.*;\n",
        );
        for import in scripts.imports {
            text.push_str(&format!("import {import};\n"));
        }
        text.push_str(&format!(
            "public abstract class {name} extends javawc.internal.HttpJspBase {{\n{}\n",
            scripts.declarations
        ));
        for (id, body) in scripts.blocks.iter().enumerate() {
            let parameters = &scripts.parameters[id];
            text.push_str(&format!("protected final void _jwcBlock{id}(HttpServletRequest request, HttpServletResponse response, JspWriter out, PageContext pageContext{parameters}) throws Throwable {{\nObject page=this;\nServletConfig config=getServletConfig();\nServletContext application=getServletContext();\n"));
            if session {
                text.push_str("HttpSession session=request.getSession();\n");
            }
            text.push_str(&body);
            text.push_str("}\n");
        }
        text.push_str("}\n");
        self.0.push((
            path.into(),
            format!("{name}.java"),
            text.encode_utf16().collect(),
        ));
        Some(parent)
    }
    pub(super) fn compile<R: Read + Seek>(
        self,
        archive: &mut BinaryArchive<R>,
        classes: &mut BTreeMap<String, Vec<u8>>,
    ) -> Result<()> {
        if self.0.is_empty() {
            return Ok(());
        }
        let release = archive
            .target_release()
            .to_string()
            .parse()
            .map_err(anyhow::Error::msg)?;
        let mut cp = ClassPath::with_platform(release);
        // Apply the runtime's class precedence before parsing any shadowed bytes.
        let mut seen = std::collections::HashSet::new();
        for unit in archive.class_unit_order() {
            for entry in 0..archive.units()[unit].entries.len() {
                let item = &archive.units()[unit].entries[entry];
                if !item.is_class() || item.name.starts_with("META-INF/") {
                    continue;
                }
                let name = item.name.strip_suffix(".class").unwrap();
                if name.starts_with("java/")
                    || crate::wasm::bytecode::declarations::runtime_class_exists(
                        archive.target_release(),
                        archive.opentelemetry,
                        name,
                    )
                    || !seen.insert(name.to_owned())
                {
                    continue;
                }
                cp.add_class_directory(
                    &[(item.name.clone(), archive.read_entry(unit, entry)?)],
                    release,
                    false,
                )?;
            }
        }
        // Compiler-only declaration. The implementation is a runtime builtin.
        let base:Vec<u16>="package javawc.internal; public abstract class HttpJspBase extends jakarta.servlet.http.HttpServlet implements jakarta.servlet.jsp.HttpJspPage { public void jspInit() {} public void jspDestroy() {} }".encode_utf16().collect();
        let mut files: Vec<_> = self
            .0
            .iter()
            .map(|(_, name, text)| SourceFile {
                file_name: name,
                text,
            })
            .collect();
        files.push(SourceFile {
            file_name: "HttpJspBase.java",
            text: &base,
        });
        let outputs = emit::compile(&files, release, &cp).map_err(|err| {
            let path = err
                .downcast_ref::<emit::CompileError>()
                .and_then(|e| self.0.get(e.source_index))
                .map_or("JSP", |entry| entry.0.as_str());
            err.context(format!("compiling Java source in {path}"))
        })?;
        for out in outputs {
            if out.source_index == self.0.len() {
                continue;
            }
            let prefix = self
                .0
                .get(out.source_index)
                .context("unknown JSP source")?
                .1
                .trim_end_matches(".java");
            let expected = format!("javawc/pages/{prefix}");
            ensure!(
                out.internal_name == expected
                    || out.internal_name.starts_with(&format!("{expected}$")),
                "unexpected JSP class {}",
                out.internal_name
            );
            ensure!(
                classes.insert(out.internal_name, out.bytes).is_none(),
                "duplicate JSP class"
            );
        }
        Ok(())
    }
}

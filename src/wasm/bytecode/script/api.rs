use super::{Class, Class::*};
type Entry = (&'static str, &'static str, &'static [&'static str], u16);
pub(super) fn entries(kind: Class) -> &'static [Entry] {
    match kind {
        WasmFactory | WasmEngine | WasmCompiled => provider(kind),
        Compilable => &[
            (
                "compile",
                "(Ljava/lang/String;)Ljavax/script/CompiledScript;",
                &["javax/script/ScriptException"],
                1025,
            ),
            (
                "compile",
                "(Ljava/io/Reader;)Ljavax/script/CompiledScript;",
                &["javax/script/ScriptException"],
                1025,
            ),
        ],
        ScriptException => &[
            ("<init>", "(Ljava/lang/String;)V", &[], 1),
            ("<init>", "(Ljava/lang/Exception;)V", &[], 1),
            ("<init>", "(Ljava/lang/String;Ljava/lang/String;I)V", &[], 1),
            (
                "<init>",
                "(Ljava/lang/String;Ljava/lang/String;II)V",
                &[],
                1,
            ),
            ("getMessage", "()Ljava/lang/String;", &[], 1),
            ("getLineNumber", "()I", &[], 1),
            ("getColumnNumber", "()I", &[], 1),
            ("getFileName", "()Ljava/lang/String;", &[], 1),
        ],
        SimpleBindings => &[
            ("<init>", "(Ljava/util/Map;)V", &[], 1),
            ("<init>", "()V", &[], 1),
            (
                "put",
                "(Ljava/lang/String;Ljava/lang/Object;)Ljava/lang/Object;",
                &[],
                1,
            ),
            ("putAll", "(Ljava/util/Map;)V", &[], 1),
            ("clear", "()V", &[], 1),
            ("containsKey", "(Ljava/lang/Object;)Z", &[], 1),
            ("containsValue", "(Ljava/lang/Object;)Z", &[], 1),
            ("entrySet", "()Ljava/util/Set;", &[], 1),
            ("get", "(Ljava/lang/Object;)Ljava/lang/Object;", &[], 1),
            ("isEmpty", "()Z", &[], 1),
            ("keySet", "()Ljava/util/Set;", &[], 1),
            ("remove", "(Ljava/lang/Object;)Ljava/lang/Object;", &[], 1),
            ("size", "()I", &[], 1),
            ("values", "()Ljava/util/Collection;", &[], 1),
            (
                "put",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                &[],
                4161,
            ),
        ],
        ScriptContext => &[
            ("setBindings", "(Ljavax/script/Bindings;I)V", &[], 1025),
            ("getBindings", "(I)Ljavax/script/Bindings;", &[], 1025),
            (
                "setAttribute",
                "(Ljava/lang/String;Ljava/lang/Object;I)V",
                &[],
                1025,
            ),
            (
                "getAttribute",
                "(Ljava/lang/String;I)Ljava/lang/Object;",
                &[],
                1025,
            ),
            (
                "removeAttribute",
                "(Ljava/lang/String;I)Ljava/lang/Object;",
                &[],
                1025,
            ),
            (
                "getAttribute",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[],
                1025,
            ),
            ("getAttributesScope", "(Ljava/lang/String;)I", &[], 1025),
            ("getWriter", "()Ljava/io/Writer;", &[], 1025),
            ("getErrorWriter", "()Ljava/io/Writer;", &[], 1025),
            ("setWriter", "(Ljava/io/Writer;)V", &[], 1025),
            ("setErrorWriter", "(Ljava/io/Writer;)V", &[], 1025),
            ("getReader", "()Ljava/io/Reader;", &[], 1025),
            ("setReader", "(Ljava/io/Reader;)V", &[], 1025),
            ("getScopes", "()Ljava/util/List;", &[], 1025),
        ],
        ScriptEngineFactory => &[
            ("getEngineName", "()Ljava/lang/String;", &[], 1025),
            ("getEngineVersion", "()Ljava/lang/String;", &[], 1025),
            ("getExtensions", "()Ljava/util/List;", &[], 1025),
            ("getMimeTypes", "()Ljava/util/List;", &[], 1025),
            ("getNames", "()Ljava/util/List;", &[], 1025),
            ("getLanguageName", "()Ljava/lang/String;", &[], 1025),
            ("getLanguageVersion", "()Ljava/lang/String;", &[], 1025),
            (
                "getParameter",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[],
                1025,
            ),
            (
                "getMethodCallSyntax",
                "(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;)Ljava/lang/String;",
                &[],
                1153,
            ),
            (
                "getOutputStatement",
                "(Ljava/lang/String;)Ljava/lang/String;",
                &[],
                1025,
            ),
            (
                "getProgram",
                "([Ljava/lang/String;)Ljava/lang/String;",
                &[],
                1153,
            ),
            (
                "getScriptEngine",
                "()Ljavax/script/ScriptEngine;",
                &[],
                1025,
            ),
        ],
        ScriptEngine => &[
            (
                "eval",
                "(Ljava/lang/String;Ljavax/script/ScriptContext;)Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1025,
            ),
            (
                "eval",
                "(Ljava/io/Reader;Ljavax/script/ScriptContext;)Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1025,
            ),
            (
                "eval",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1025,
            ),
            (
                "eval",
                "(Ljava/io/Reader;)Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1025,
            ),
            (
                "eval",
                "(Ljava/lang/String;Ljavax/script/Bindings;)Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1025,
            ),
            (
                "eval",
                "(Ljava/io/Reader;Ljavax/script/Bindings;)Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1025,
            ),
            ("put", "(Ljava/lang/String;Ljava/lang/Object;)V", &[], 1025),
            ("get", "(Ljava/lang/String;)Ljava/lang/Object;", &[], 1025),
            ("getBindings", "(I)Ljavax/script/Bindings;", &[], 1025),
            ("setBindings", "(Ljavax/script/Bindings;I)V", &[], 1025),
            ("createBindings", "()Ljavax/script/Bindings;", &[], 1025),
            ("getContext", "()Ljavax/script/ScriptContext;", &[], 1025),
            ("setContext", "(Ljavax/script/ScriptContext;)V", &[], 1025),
            (
                "getFactory",
                "()Ljavax/script/ScriptEngineFactory;",
                &[],
                1025,
            ),
        ],
        Invocable => &[
            (
                "invokeMethod",
                "(Ljava/lang/Object;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/Object;",
                &[
                    "javax/script/ScriptException",
                    "java/lang/NoSuchMethodException",
                ],
                1153,
            ),
            (
                "invokeFunction",
                "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/Object;",
                &[
                    "javax/script/ScriptException",
                    "java/lang/NoSuchMethodException",
                ],
                1153,
            ),
            (
                "getInterface",
                "(Ljava/lang/Class;)Ljava/lang/Object;",
                &[],
                1025,
            ),
            (
                "getInterface",
                "(Ljava/lang/Object;Ljava/lang/Class;)Ljava/lang/Object;",
                &[],
                1025,
            ),
        ],
        ScriptEngineManager => &[
            ("<init>", "()V", &[], 1),
            ("<init>", "(Ljava/lang/ClassLoader;)V", &[], 1),
            ("setBindings", "(Ljavax/script/Bindings;)V", &[], 1),
            ("getBindings", "()Ljavax/script/Bindings;", &[], 1),
            ("put", "(Ljava/lang/String;Ljava/lang/Object;)V", &[], 1),
            ("get", "(Ljava/lang/String;)Ljava/lang/Object;", &[], 1),
            (
                "getEngineByName",
                "(Ljava/lang/String;)Ljavax/script/ScriptEngine;",
                &[],
                1,
            ),
            (
                "getEngineByExtension",
                "(Ljava/lang/String;)Ljavax/script/ScriptEngine;",
                &[],
                1,
            ),
            (
                "getEngineByMimeType",
                "(Ljava/lang/String;)Ljavax/script/ScriptEngine;",
                &[],
                1,
            ),
            ("getEngineFactories", "()Ljava/util/List;", &[], 1),
            (
                "registerEngineName",
                "(Ljava/lang/String;Ljavax/script/ScriptEngineFactory;)V",
                &[],
                1,
            ),
            (
                "registerEngineMimeType",
                "(Ljava/lang/String;Ljavax/script/ScriptEngineFactory;)V",
                &[],
                1,
            ),
            (
                "registerEngineExtension",
                "(Ljava/lang/String;Ljavax/script/ScriptEngineFactory;)V",
                &[],
                1,
            ),
        ],
        CompiledScript => &[
            ("<init>", "()V", &[], 1),
            (
                "eval",
                "(Ljavax/script/ScriptContext;)Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1025,
            ),
            (
                "eval",
                "(Ljavax/script/Bindings;)Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1,
            ),
            (
                "eval",
                "()Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1,
            ),
            ("getEngine", "()Ljavax/script/ScriptEngine;", &[], 1025),
        ],
        AbstractScriptEngine => &[
            ("<init>", "()V", &[], 1),
            ("<init>", "(Ljavax/script/Bindings;)V", &[], 1),
            ("setContext", "(Ljavax/script/ScriptContext;)V", &[], 1),
            ("getContext", "()Ljavax/script/ScriptContext;", &[], 1),
            ("getBindings", "(I)Ljavax/script/Bindings;", &[], 1),
            ("setBindings", "(Ljavax/script/Bindings;I)V", &[], 1),
            ("put", "(Ljava/lang/String;Ljava/lang/Object;)V", &[], 1),
            ("get", "(Ljava/lang/String;)Ljava/lang/Object;", &[], 1),
            (
                "eval",
                "(Ljava/io/Reader;Ljavax/script/Bindings;)Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1,
            ),
            (
                "eval",
                "(Ljava/lang/String;Ljavax/script/Bindings;)Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1,
            ),
            (
                "eval",
                "(Ljava/io/Reader;)Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1,
            ),
            (
                "eval",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1,
            ),
            (
                "getScriptContext",
                "(Ljavax/script/Bindings;)Ljavax/script/ScriptContext;",
                &[],
                4,
            ),
        ],
        Bindings => &[
            (
                "put",
                "(Ljava/lang/String;Ljava/lang/Object;)Ljava/lang/Object;",
                &[],
                1025,
            ),
            ("putAll", "(Ljava/util/Map;)V", &[], 1025),
            ("containsKey", "(Ljava/lang/Object;)Z", &[], 1025),
            ("get", "(Ljava/lang/Object;)Ljava/lang/Object;", &[], 1025),
            (
                "remove",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                &[],
                1025,
            ),
            (
                "put",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                &[],
                4161,
            ),
        ],
        SimpleScriptContext => &[
            ("<init>", "()V", &[], 1),
            ("setBindings", "(Ljavax/script/Bindings;I)V", &[], 1),
            (
                "getAttribute",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[],
                1,
            ),
            (
                "getAttribute",
                "(Ljava/lang/String;I)Ljava/lang/Object;",
                &[],
                1,
            ),
            (
                "removeAttribute",
                "(Ljava/lang/String;I)Ljava/lang/Object;",
                &[],
                1,
            ),
            (
                "setAttribute",
                "(Ljava/lang/String;Ljava/lang/Object;I)V",
                &[],
                1,
            ),
            ("getWriter", "()Ljava/io/Writer;", &[], 1),
            ("getReader", "()Ljava/io/Reader;", &[], 1),
            ("setReader", "(Ljava/io/Reader;)V", &[], 1),
            ("setWriter", "(Ljava/io/Writer;)V", &[], 1),
            ("getErrorWriter", "()Ljava/io/Writer;", &[], 1),
            ("setErrorWriter", "(Ljava/io/Writer;)V", &[], 1),
            ("getAttributesScope", "(Ljava/lang/String;)I", &[], 1),
            ("getBindings", "(I)Ljavax/script/Bindings;", &[], 1),
            ("getScopes", "()Ljava/util/List;", &[], 1),
        ],
    }
}

// Derive concrete signatures from the JSR 223 contracts. Convenience
// overloads stay on AbstractScriptEngine and CompiledScript.
fn provider(kind: Class) -> &'static [Entry] {
    use std::sync::OnceLock;
    static FACTORY: OnceLock<Vec<Entry>> = OnceLock::new();
    static ENGINE: OnceLock<Vec<Entry>> = OnceLock::new();
    static COMPILED: OnceLock<Vec<Entry>> = OnceLock::new();
    let (cache, parents): (_, &[Class]) = match kind {
        WasmFactory => (&FACTORY, &[ScriptEngineFactory]),
        WasmEngine => (&ENGINE, &[AbstractScriptEngine, Compilable, Invocable]),
        WasmCompiled => (&COMPILED, &[CompiledScript]),
        _ => unreachable!(),
    };
    cache.get_or_init(|| {
        let mut methods: Vec<Entry> = parents
            .iter()
            .flat_map(|&parent| entries(parent))
            .filter(|entry| entry.3 & 1024 != 0)
            .map(|&(n, d, e, a)| (n, d, e, a & !1024))
            .collect();
        if kind == WasmEngine {
            methods.push(("getFactory", "()Ljavax/script/ScriptEngineFactory;", &[], 1));
            methods.push(("createBindings", "()Ljavax/script/Bindings;", &[], 1));
            methods.push((
                "eval",
                "(Ljava/lang/String;Ljavax/script/ScriptContext;)Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1,
            ));
            methods.push((
                "eval",
                "(Ljava/io/Reader;Ljavax/script/ScriptContext;)Ljava/lang/Object;",
                &["javax/script/ScriptException"],
                1,
            ));
            methods.push(("close", "()V", &[], 1));
        }
        methods
    })
}

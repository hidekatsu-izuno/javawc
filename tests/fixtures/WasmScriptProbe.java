import java.io.*;
import javax.script.*;

public class WasmScriptProbe {
    static InputStream resource(String path) {
        return WasmScriptProbe.class.getResourceAsStream(path);
    }
    static void require(boolean ok) {
        if (!ok) throw new AssertionError();
    }
    static void failed(ScriptException error) {
        require(error.getCause() != null && error.getMessage() != null);
    }
    static void denied(ScriptEngine engine, String source) throws Exception {
        try {
            engine.eval(source);
            throw new AssertionError(source);
        } catch (ScriptException error) { failed(error); }
    }
    public static void main(String[] args) throws Exception {
        ScriptEngineManager manager = new ScriptEngineManager();
        manager.put("step", 3);
        ScriptEngine engine = manager.getEngineByName("wasm");
        ScriptEngine second = manager.getEngineByExtension("wasm");
        require(engine != null && second != null && engine != second);
        require(manager.getEngineByMimeType("application/wasm") != null);
        require(engine.getFactory().getNames().contains("wasm"));
        Invocable calls = (Invocable) engine;
        CompiledScript program;
        try (Reader source = new InputStreamReader(resource("/counter.wat"), "UTF-8")) {
            program = ((Compilable) engine).compile(source);
        }
        require(program.getEngine() == engine && program.eval() == null);
        System.out.println(calls.invokeFunction("next"));
        System.out.println(calls.invokeFunction("next"));
        Bindings local = engine.createBindings();
        local.put("step", 7);
        program.eval(local);
        System.out.println(calls.invokeFunction("next"));
        Object[] result = (Object[]) calls.invokeFunction("numbers", -5, 9007199254740993L, -0.0f, 2.25d);
        for (Object v : result) System.out.println(v);
        require(calls.invokeFunction("nothing") == null);
        try {
            calls.invokeFunction("absent");
            throw new AssertionError();
        } catch (NoSuchMethodException expected) {}
        try {
            calls.invokeFunction("numbers", 1L, 2L, 3f, 4d);
            throw new AssertionError();
        } catch (ScriptException expected) { failed(expected); }
        try (InputStream binary = resource("/counter.wasm")) {
            CompiledScript compiled = (CompiledScript) ((Invocable) second).invokeMethod(binary, "compile");
            compiled.eval();
        }
        System.out.println(((Invocable) second).invokeFunction("next"));
        System.out.println(calls.invokeFunction("next"));
        try (InputStream binary = resource("/counter.wasm")) {
            ByteArrayOutputStream copy = new ByteArrayOutputStream();
            byte[] chunk = new byte[128];
            for (int n; (n = binary.read(chunk)) != -1;) copy.write(chunk, 0, n);
            calls.invokeMethod(copy.toByteArray(), "eval");
        }
        System.out.println(calls.invokeFunction("next"));
        try {
            calls.invokeMethod(new byte[]{0, 1, 2}, "compile");
            throw new AssertionError();
        } catch (ScriptException expected) { failed(expected); }
        try {
            engine.eval(new Reader() {
                public int read(char[] dst, int offset, int length) throws IOException {
                    throw new IOException("source");
                }
                public void close() {}
            });
            throw new AssertionError();
        } catch (ScriptException expected) {
            require(expected.getCause() instanceof IOException);
        }
        denied(engine, "(module");
        denied(engine, "(module (func (result i32) f64.const 0))");
        denied(engine, "(module (import \"wasi_snapshot_preview1\" \"fd_write\" (func)))");
        denied(engine, "(module (import \"host\" \"network\" (func)))");
        denied(engine, "(module (import \"bindings\" \"missing\" (global i64)))");
        denied(engine, "(module (memory 257))");
        denied(engine, "(module (table 16385 funcref))");
        denied(engine, "(module (import \"bindings\" \"step\" (global (mut i32))))");
        denied(engine, "(module (func $f unreachable) (start $f))");
        System.out.println(calls.invokeFunction("next"));
        for (String name : new String[]{"trap", "spin"}) {
            try {
                calls.invokeFunction(name);
                throw new AssertionError();
            } catch (ScriptException expected) { failed(expected); }
        }
        engine.eval(new StringReader("(module (func (export \"read\") (result i32) i32.const 42))"));
        System.out.println(calls.invokeFunction("read"));
        ((AutoCloseable) engine).close();
        try {
            calls.invokeFunction("read");
            throw new AssertionError();
        } catch (ScriptException expected) { failed(expected); }
        engine.eval("(module)");
        System.out.println("ok");
    }
}

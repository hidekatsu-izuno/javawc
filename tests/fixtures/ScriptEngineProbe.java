import java.io.Reader;
import java.io.StringReader;
import java.util.Collections;
import java.util.List;
import javax.script.*;

public class ScriptEngineProbe {
    public static class Factory implements ScriptEngineFactory {
        public String getEngineName() { return "Lookup"; }
        public String getEngineVersion() { return "1"; }
        public List<String> getExtensions() { return Collections.singletonList("lookup"); }
        public List<String> getMimeTypes() { return Collections.singletonList("text/lookup"); }
        public List<String> getNames() { return Collections.singletonList("lookup"); }
        public String getLanguageName() { return "Lookup"; }
        public String getLanguageVersion() { return "1"; }
        public Object getParameter(String key) { return null; }
        public String getMethodCallSyntax(String o, String m, String... a) { return null; }
        public String getOutputStatement(String s) { return s; }
        public String getProgram(String... s) { return s[0]; }
        public ScriptEngine getScriptEngine() { return new Lookup(this); }
    }

    static class Lookup extends AbstractScriptEngine implements Compilable {
        final Factory factory;
        Lookup(Factory f) { factory = f; }
        public ScriptEngineFactory getFactory() { return factory; }
        public Bindings createBindings() { return new SimpleBindings(); }
        public Object eval(String name, ScriptContext c) { return c.getAttribute(name); }
        public Object eval(Reader r, ScriptContext c) { return c.getAttribute("reader"); }
        public CompiledScript compile(Reader r) { return compile("reader"); }
        public CompiledScript compile(final String key) {
            return new CompiledScript() {
                public ScriptEngine getEngine() { return Lookup.this; }
                public Object eval(ScriptContext c) { return c.getAttribute(key); }
            };
        }
    }

    public static void main(String[] args) throws Exception {
        ScriptEngineManager manager = new ScriptEngineManager();
        for (ScriptEngineFactory factory : manager.getEngineFactories()) {
            if (factory.getEngineName().equals("Lookup")) System.out.println("discovered");
        }
        manager.put("key", "global");
        System.out.println(manager.get("key"));
        ScriptEngine e = manager.getEngineByName("lookup");
        System.out.println(e.getBindings(200) == manager.getBindings());
        System.out.println(e.eval("key"));
        e.put("key", "default");
        System.out.println(e.get("key"));
        Bindings b = e.createBindings();
        b.put("key", "temporary");
        b.put("reader", "stream");
        System.out.println(e.eval("key", b));
        System.out.println(e.eval(new StringReader(""), b));
        System.out.println(e.eval("key"));
        CompiledScript c = ((Compilable)e).compile("key");
        System.out.println(c.eval(b));
        System.out.println(c.eval((Bindings)null));
        System.out.println(c.eval());
        System.out.println(manager.getEngineByExtension("lookup").eval("key"));
        System.out.println(manager.getEngineByMimeType("text/lookup").eval("key"));
        manager.registerEngineName("wasm", e.getFactory());
        System.out.println(manager.getEngineByName("wasm").eval("key"));
        manager.registerEngineName("alias", e.getFactory());
        System.out.println(manager.getEngineByName("alias").eval("key"));
        System.out.println(manager.getEngineByName("unknown-engine") == null);
        System.out.println(new ScriptEngineManager(ScriptEngineProbe.class.getClassLoader())
                           .getEngineByName("lookup") != null);
    }
}

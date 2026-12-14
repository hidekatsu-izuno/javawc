import java.io.StringReader;
import java.io.StringWriter;
import java.util.HashMap;
import java.util.Map;
import javax.script.*;

public class ScriptContextProbe {
    public static void main(String[] args) {
        Map<String,Object> backing = new HashMap<>();
        Bindings local = new SimpleBindings(backing);
        local.put("first", 1);
        SimpleBindings copy = new SimpleBindings();
        copy.putAll(local);
        System.out.println(copy.size());
        System.out.println(copy.get("first"));
        local.put("first", 2);
        System.out.println(backing.get("first"));
        System.out.println(local.containsValue(2));
        System.out.println(local.entrySet().size());
        System.out.println(local.keySet().contains("first"));
        System.out.println(local.values().contains(2));
        try { local.get(null); } catch (NullPointerException ex) { System.out.println("null"); }
        try { local.put("", 1); } catch (IllegalArgumentException ex) { System.out.println("empty"); }
        try { local.remove(3); } catch (ClassCastException ex) { System.out.println("type"); }

        ScriptContext context = new SimpleScriptContext();
        System.out.println(context.getScopes());
        System.out.println(context.getWriter() != null && context.getReader() != null &&
                           context.getErrorWriter() != null);
        StringReader reader = new StringReader("input");
        StringWriter output = new StringWriter();
        context.setReader(reader);
        context.setWriter(output);
        System.out.println(context.getReader() == reader && context.getWriter() == output);
        context.setBindings(local, ScriptContext.ENGINE_SCOPE);
        context.setBindings(copy, ScriptContext.GLOBAL_SCOPE);
        System.out.println(context.getAttribute("first"));
        System.out.println(context.getAttributesScope("first"));
        context.setAttribute("first", null, ScriptContext.ENGINE_SCOPE);
        System.out.println(context.getAttribute("first"));
        System.out.println(context.getAttributesScope("first"));
        context.removeAttribute("first", ScriptContext.ENGINE_SCOPE);
        System.out.println(context.getAttributesScope("first"));
        System.out.println(context.getAttribute("first"));
        context.setBindings(null, ScriptContext.GLOBAL_SCOPE);
        System.out.println(context.getAttributesScope("first"));
        try { context.getBindings(90); } catch (IllegalArgumentException ex) { System.out.println("scope"); }
        try { context.setBindings(null, 100); } catch (NullPointerException ex) { System.out.println("bindings"); }

        ScriptException error = new ScriptException("bad", "test", 2, 4);
        System.out.println(error.getMessage());
        System.out.println(error.getFileName());
        System.out.println(error.getLineNumber());
        System.out.println(error.getColumnNumber());
        Exception cause = new Exception("source");
        ScriptException wrapped = new ScriptException(cause);
        System.out.println(wrapped.getCause() == cause);
        System.out.println(wrapped.getMessage());
    }
}

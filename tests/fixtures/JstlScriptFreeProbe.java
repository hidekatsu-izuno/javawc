import jakarta.servlet.jsp.jstl.tlv.ScriptFreeTLV;
import jakarta.servlet.jsp.tagext.PageData;
import jakarta.servlet.jsp.tagext.ValidationMessage;
import java.io.ByteArrayInputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Map;

public class JstlScriptFreeProbe {
    static final class Page extends PageData {
        final String source;
        boolean closed;

        Page(String content) {
            source = "<jsp:root xmlns:jsp='http://java.sun.com/JSP/Page' xmlns:other='http://java.sun.com/JSP/Page'>"
                    + content + "</jsp:root>";
        }

        public InputStream getInputStream() {
            return new ByteArrayInputStream(source.getBytes(StandardCharsets.UTF_8)) {
                @Override public void close() { closed = true; }
            };
        }
    }

    static void check(ScriptFreeTLV validator, String content) {
        Page page = new Page(content);
        ValidationMessage[] result = validator.validate("prefix", "urn:taglib", page);
        System.out.print(page.closed + "/");
        if (result == null) System.out.println("ok");
        else System.out.println(result.length + "/" + result[0].getId() + "/" + result[0].getMessage());
    }

    public static void main(String[] args) {
        ScriptFreeTLV validator = new ScriptFreeTLV();
        String mixed = "<jsp:scriptlet/><jsp:declaration/><jsp:scriptlet/><jsp:expression/>"
                + "<tag one='%=abc%' two='%=def%' three='%=abc' four=' %=abc%'/>";
        check(validator, "<other:scriptlet/><declaration/><!-- <jsp:scriptlet/> --><test a='${ok}'/>");
        check(validator, mixed);
        check(validator, "<jsp:expression/>");
        check(validator, "<tag attr='%=foo%'/>");
        Map<String,Object> init = new HashMap<>();
        init.put("allowDeclarations", "True");
        init.put("allowExpressions", " yes ");
        init.put("allowRTExpressions", "TRUE");
        validator.setInitParameters(init);
        System.out.println(validator.getInitParameters() == init);
        init.put("allowScriptlets", "true");
        init.put("allowExpressions", "true");
        check(validator, mixed);
        validator.setInitParameters(init);
        check(validator, mixed);
        init.clear();
        init.put("allowExpressions", 1);
        try {
            validator.setInitParameters(init);
        } catch (ClassCastException expected) {
            System.out.println("bad option");
        }
        check(validator, mixed);
        init.clear();
        validator.setInitParameters(init);
        check(validator, mixed);
    }
}

import jakarta.servlet.jsp.jstl.tlv.PermittedTaglibsTLV;
import jakarta.servlet.jsp.tagext.PageData;
import jakarta.servlet.jsp.tagext.ValidationMessage;
import java.io.ByteArrayInputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Map;

public class JstlPermittedProbe {
    static final class Page extends PageData {
        final String xml;
        Page(String attrs) {
            xml = "<jsp:root xmlns:jsp='http://java.sun.com/JSP/Page' version='2.0' "
                    + attrs + "><child xmlns:nested='urn:child'/></jsp:root>";
        }
        public InputStream getInputStream() {
            return new ByteArrayInputStream(xml.getBytes(StandardCharsets.UTF_8));
        }
    }

    static void check(PermittedTaglibsTLV validator, String attrs) {
        ValidationMessage[] result = validator.validate("test", "urn:self", new Page(attrs));
        if (result == null) System.out.println("ok");
        else System.out.println(result.length + "/" + result[0].getId() + "/" + result[0].getMessage());
    }

    public static void main(String[] args) {
        PermittedTaglibsTLV validator = new PermittedTaglibsTLV();
        Map<String,Object> init = new HashMap<>();
        validator.setInitParameters(init);
        try {
            check(validator, "");
        } catch (NullPointerException expected) {
            System.out.println("missing parameter");
        }
        init.put("permittedTaglibs", 7);
        try {
            check(validator, "");
        } catch (ClassCastException expected) {
            System.out.println("bad parameter");
        }
        init.put("permittedTaglibs", " urn:ok\t urn:ok\n");
        check(validator, "xmlns='urn:default' xmlns:own='urn:self' xmlns:a='urn:ok'");
        check(validator, "xmlns:b='urn:no'");
        check(validator, "");
        validator.release();
        check(validator, "");
        init.put("permittedTaglibs", "urn:ok\t urn:second");
        check(validator, "xmlns:a='urn:ok' xmlns:b='urn:second'");
        init.put("permittedTaglibs", "");
        check(validator, "xmlns:a='urn:ok'");
    }
}

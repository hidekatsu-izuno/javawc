import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.bootstrap.DOMImplementationRegistry;
import org.w3c.dom.ls.*;
import org.xml.sax.SAXParseException;

public class XmlValidationReuseProbe implements LSResourceResolver {
    final DOMImplementationLS dom;
    String type;
    String returned;
    XmlValidationReuseProbe() throws Exception {
        dom = (DOMImplementationLS)DOMImplementationRegistry.newInstance().getDOMImplementation("LS");
    }
    public LSInput resolveResource(String kind, String ns, String pub, String sys, String base) {
        System.out.println("resolve " + ns + " " + sys + " " + returned + " " + type);
        LSInput result = dom.createLSInput();
        result.setStringData("<x:schema xmlns:x='http://www.w3.org/2001/XMLSchema' targetNamespace='urn:t'>"
            + "<x:element name='value' type='x:" + type + "'/></x:schema>");
        result.setSystemId(returned);
        return result;
    }
    void check(Validator v, String hint, String uri, String name) throws Exception {
        type = name;
        returned = uri;
        String xml = "<value xmlns='urn:t' xmlns:i='http://www.w3.org/2001/XMLSchema-instance'"
            + (hint == null ? "" : " i:schemaLocation='urn:t " + hint + "'") + ">word</value>";
        v.setResourceResolver(this);
        try {
            v.validate(new StreamSource(new StringReader(xml), "file:/doc/input.xml"));
            System.out.println("valid");
        } catch (SAXParseException e) {
            System.out.println("invalid");
        }
    }
    public static void main(String[] args) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        XmlValidationReuseProbe h = new XmlValidationReuseProbe();
        for (String uri : new String[]{"file:/doc/a.xsd", "file:/alt.xsd", null}) {
            Schema schema = f.newSchema();
            Validator v = schema.newValidator();
            h.check(v, "a.xsd", uri, "string");
            h.check(v, "a.xsd", uri, "integer");
            h.check(v, "b.xsd", uri, "integer");
            h.check(v, null, uri, "integer");
            v.reset();
            System.out.println("reset");
            h.check(v, "a.xsd", uri, "integer");
            System.out.println("validator");
            h.check(schema.newValidator(), "a.xsd", uri, "integer");
            System.out.println("different hint");
            h.check(schema.newValidator(), "b.xsd", uri, "integer");
            System.out.println("different result id");
            h.check(schema.newValidator(), "a.xsd", "file:/changed.xsd", "integer");
            System.out.println("missing hint");
            h.check(schema.newValidator(), null, uri, "integer");
            System.out.println("schema");
            h.check(f.newSchema().newValidator(), "a.xsd", uri, "integer");
        }
    }
}

import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.transform.Source;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.bootstrap.DOMImplementationRegistry;
import org.w3c.dom.ls.*;
import org.xml.sax.SAXParseException;

public class XmlValidationRedefineProbe {
    static final String HEAD = "<s:schema xmlns:s='http://www.w3.org/2001/XMLSchema' ";
    static final String TYPES = HEAD + "targetNamespace='urn:types'>"
        + "<s:simpleType name='Count'><s:restriction base='s:integer'>"
        + "<s:minInclusive value='1'/></s:restriction></s:simpleType></s:schema>";
    static final String ROOT = HEAD + "xmlns:t='urn:types' targetNamespace='urn:types'>";
    static final String ELEMENT = "<s:element name='total' type='t:Count'/></s:schema>";

    static StreamSource source(String s, String id) {
        return new StreamSource(new StringReader(s), "file:/orders/" + id);
    }
    static void check(Schema schema) throws Exception {
        Validator v = schema.newValidator();
        for (int n : new int[]{0, 1, 5, 6}) {
            try {
                v.validate(source("<total xmlns='urn:types'>" + n + "</total>", "order.xml"));
                System.out.println("valid " + n);
            } catch (SAXParseException e) {
                System.out.println("invalid " + n);
            }
        }
    }
    public static void main(String[] args) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        DOMImplementationLS dom = (DOMImplementationLS)DOMImplementationRegistry.newInstance()
            .getDOMImplementation("LS");
        f.setResourceResolver((type, ns, pub, system, base) -> {
            System.out.println(ns + "/" + system + "/" + base);
            LSInput input = dom.createLSInput();
            if ("plain.xsd".equals(system))
                input.setStringData(TYPES.replace("targetNamespace='urn:types'", ""));
            else if ("mismatch.xsd".equals(system))
                input.setStringData(TYPES.replace("urn:types", "urn:wrong"));
            else
                input.setStringData(TYPES);
            return input;
        });
        check(f.newSchema(source(ROOT + "<s:redefine schemaLocation='types.xsd'>"
            + "<s:simpleType name='Count'><s:restriction base='t:Count'>"
            + "<s:maxInclusive value='5'/></s:restriction></s:simpleType></s:redefine>"
            + ELEMENT, "order.xsd")));
        check(f.newSchema(source(ROOT + "<s:include schemaLocation='plain.xsd'/>" + ELEMENT, "order.xsd")));
        try {
            f.newSchema(source(ROOT + "<s:include schemaLocation='mismatch.xsd'/>" + ELEMENT, "order.xsd"));
        } catch (SAXParseException expected) {
            System.out.println("namespace mismatch");
        }
        f.setResourceResolver(null);
        String other = HEAD + "targetNamespace='urn:other' xmlns:t='urn:types'>"
            + "<s:import namespace='urn:types'/>" + ELEMENT;
        Validator v = f.newSchema(new Source[]{source(TYPES, "types.xsd"), source(other, "other.xsd")}).newValidator();
        v.validate(source("<total xmlns='urn:other'>3</total>", "order.xml"));
        System.out.println("previously supplied");
    }
}

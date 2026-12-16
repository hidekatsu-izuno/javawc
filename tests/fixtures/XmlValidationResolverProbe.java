import java.io.ByteArrayInputStream;
import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.bootstrap.DOMImplementationRegistry;
import org.w3c.dom.ls.*;
import org.xml.sax.SAXParseException;

public class XmlValidationResolverProbe implements LSResourceResolver {
    static final String HEADER = "<xs:schema xmlns:xs='http://www.w3.org/2001/XMLSchema' ";
    static final String ROOT = HEADER + "xmlns:t='urn:count' targetNamespace='urn:orders'>"
            + "<xs:import namespace='urn:count' schemaLocation='lib/types.xsd'/>"
            + "<xs:element name='order' type='t:Count'/></xs:schema>";
    static final String TYPES = HEADER + "targetNamespace='urn:count'>"
            + "<xs:include schemaLocation='count.xsd'/></xs:schema>";
    static final String COUNT = HEADER + "targetNamespace='urn:count'>"
            + "<xs:simpleType name='Count'><xs:restriction base='xs:integer'>"
            + "<xs:minInclusive value='1'/></xs:restriction></xs:simpleType></xs:schema>";
    final DOMImplementationLS dom;
    int mode;

    XmlValidationResolverProbe() throws Exception {
        dom = (DOMImplementationLS) DOMImplementationRegistry.newInstance().getDOMImplementation("LS");
    }

    public LSInput resolveResource(String type, String ns, String pub, String system, String base) {
        System.out.println(type + "/" + ns + "/" + pub + "/" + system + "/" + base);
        LSInput result = dom.createLSInput();
        if ("lib/types.xsd".equals(system)) {
            result.setSystemId("file:/app/lib/types.xsd");
            result.setCharacterStream(new StringReader(TYPES));
        } else if ("count.xsd".equals(system)) {
            if (mode == 0) result.setStringData(COUNT);
            if (mode == 1) result.setByteStream(new ByteArrayInputStream(COUNT.getBytes(java.nio.charset.StandardCharsets.UTF_8)));
            if (mode == 2) result.setStringData("<broken/>");
            if (mode == 3) throw new IllegalStateException("resolver");
        } else throw new AssertionError(system);
        return result;
    }

    static void check(Validator validator, String value) throws Exception {
        try {
            validator.validate(new StreamSource(new StringReader("<order xmlns='urn:orders'>" + value + "</order>")));
            System.out.println("valid " + value);
        } catch (SAXParseException ex) {
            System.out.println("invalid " + value);
        }
    }

    public static void main(String[] args) throws Exception {
        SchemaFactory factory = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        XmlValidationResolverProbe resolver = new XmlValidationResolverProbe();
        System.out.println(factory.getResourceResolver() == null);
        factory.setResourceResolver(resolver);
        System.out.println(factory.getResourceResolver() == resolver);
        for (int i = 0; i < 4; ++i) {
            resolver.mode = i;
            try {
                Validator validator = factory.newSchema(new StreamSource(
                        new StringReader(ROOT), "file:/app/main.xsd")).newValidator();
                System.out.println(validator.getResourceResolver() == null);
                validator.setResourceResolver(resolver);
                System.out.println(validator.getResourceResolver() == resolver);
                validator.reset();
                System.out.println(validator.getResourceResolver() == null);
                check(validator, "1");
                check(validator, "0");
                check(validator, "x");
            } catch (SAXParseException expected) {
                System.out.println("invalid schema");
            } catch (IllegalStateException expected) {
                System.out.println(expected.getMessage());
            }
        }
        factory.setResourceResolver(null);
        System.out.println(factory.getResourceResolver() == null);
    }
}

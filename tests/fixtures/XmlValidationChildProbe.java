import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.bootstrap.DOMImplementationRegistry;
import org.w3c.dom.ls.*;
import org.xml.sax.SAXParseException;

public class XmlValidationChildProbe implements LSResourceResolver {
    final DOMImplementationLS dom;
    String mode = "strict";
    XmlValidationChildProbe() throws Exception {
        dom = (DOMImplementationLS)DOMImplementationRegistry.newInstance().getDOMImplementation("LS");
    }
    public LSInput resolveResource(String type, String ns, String pub, String sys, String base) {
        System.out.println("request " + ns + " " + sys + " " + base);
        if ("urn:missing".equals(ns)) return null;
        LSInput result = dom.createLSInput();
        String body = "urn:root".equals(ns)
            ? "<x:element name='root'><x:complexType><x:sequence>"
              + "<x:any processContents='" + mode + "' maxOccurs='unbounded'/>"
              + "</x:sequence></x:complexType></x:element>"
            : "<x:element name='n' type='x:integer'/>";
        if ("urn:root".equals(ns)) {
            if ("implicit".equals(mode)) body = "<x:element name='root'/>";
            if ("anyType".equals(mode)) body = "<x:element name='root' type='x:anyType'/>";
            if (mode.startsWith("local")) {
                String typeAttribute = mode.equals("localExplicit") ? " type='x:anyType'" : "";
                String sequence = "<x:sequence><x:element name='box'" + typeAttribute + "/></x:sequence>";
                body = mode.equals("localNamed")
                    ? "<x:complexType name='BoxType'>" + sequence + "</x:complexType>"
                        + "<x:element name='root' type='r:BoxType'/>"
                    : "<x:element name='root'><x:complexType>" + sequence + "</x:complexType></x:element>";
            }
            if (mode.startsWith("base")) {
                String open = mode.equals("baseLocal")
                    ? "<x:element name='box'/>"
                    : "<x:any namespace='##other' processContents='lax' maxOccurs='unbounded'/>";
                body = "<x:complexType name='Base'><x:sequence>" + open + "</x:sequence></x:complexType>"
                    + "<x:complexType name='Middle'><x:complexContent><x:extension base='r:Base'/>"
                    + "</x:complexContent></x:complexType>"
                    + "<x:complexType name='Derived'><x:complexContent><x:extension base='r:Middle'/>"
                    + "</x:complexContent></x:complexType><x:element name='root' type='r:Derived'/>";
            }
        }
        result.setStringData("<x:schema xmlns:r='urn:root' xmlns:x='http://www.w3.org/2001/XMLSchema' "
            + (ns == null ? "" : "targetNamespace='" + ns + "'") + ">" + body + "</x:schema>");
        result.setSystemId(sys);
        return result;
    }
    static void check(Validator v, String hints, String children) throws Exception {
        String xml = "<root xmlns='urn:root' xmlns:i='http://www.w3.org/2001/XMLSchema-instance'"
            + " i:schemaLocation='urn:root root.xsd " + hints + "'>" + children + "</root>";
        try {
            v.validate(new StreamSource(new StringReader(xml), "file:/doc/input.xml"));
            System.out.println("valid");
        } catch (SAXParseException e) {
            System.out.println("invalid");
        }
    }
    static void events(SchemaFactory factory, XmlValidationChildProbe resolver) throws Exception {
        ValidatorHandler handler = factory.newSchema().newValidatorHandler();
        handler.setResourceResolver(resolver);
        org.xml.sax.helpers.LocatorImpl locator = new org.xml.sax.helpers.LocatorImpl();
        locator.setSystemId("file:/doc/input.xml");
        handler.setDocumentLocator(locator);
        handler.startDocument();
        String xsi = XMLConstants.W3C_XML_SCHEMA_INSTANCE_NS_URI;
        handler.startPrefixMapping("i", xsi);
        handler.startPrefixMapping("r", "urn:root");
        org.xml.sax.helpers.AttributesImpl attrs = new org.xml.sax.helpers.AttributesImpl();
        attrs.addAttribute(xsi, "schemaLocation", "i:schemaLocation", "CDATA",
            "urn:root root.xsd urn:b b.xsd urn:unused unused.xsd");
        handler.startElement("urn:root", "root", "r:root", attrs);
        for (String ns : new String[]{"urn:a", "urn:b", "urn:a", "urn:missing"}) {
            System.out.println("next " + ns);
            attrs.clear();
            if ("urn:a".equals(ns)) attrs.addAttribute(xsi, "schemaLocation", "i:schemaLocation", "CDATA", "urn:a a.xsd");
            handler.startPrefixMapping("p", ns);
            try {
                handler.startElement(ns, "n", "p:n", attrs);
            } catch (SAXParseException e) {
                System.out.println("invalid start");
                return;
            }
            handler.characters(new char[]{'1'}, 0, 1);
            handler.endElement(ns, "n", "p:n");
            handler.endPrefixMapping("p");
        }
        handler.endElement("urn:root", "root", "r:root");
        handler.endPrefixMapping("r");
        handler.endPrefixMapping("i");
        handler.endDocument();
        System.out.println("events valid");
    }
    public static void main(String[] args) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        XmlValidationChildProbe h = new XmlValidationChildProbe();
        Validator v = f.newSchema().newValidator();
        v.setResourceResolver(h);
        String a = "<n xmlns='urn:a' i:schemaLocation='urn:a a.xsd'>1</n>";
        String b = "<n xmlns='urn:b'>2</n>";
        check(v, "urn:unused unused.xsd", a + a);
        check(v, "urn:unused unused.xsd", a + a);
        check(v, "", "<n xmlns='urn:a'>bad</n>");
        check(v, "urn:b b.xsd", b + a);
        check(v, "", "<n xmlns='' i:noNamespaceSchemaLocation='num.xsd'>3</n>");
        v.reset();
        v.setResourceResolver(h);
        check(v, "urn:b b.xsd", a + b);
        check(v, "", "<n xmlns='urn:b'>bad</n>");
        for (String mode : new String[] {"strict", "lax", "skip", "implicit", "anyType"}) {
            h.mode = mode;
            System.out.println(mode);
            events(f, h);
            v = f.newSchema().newValidator();
            v.setResourceResolver(h);
            check(v, "", "<n xmlns='urn:missing'>test</n>" + a);
            check(v, "", "<n xmlns='urn:a' i:schemaLocation='urn:a a.xsd'>bad</n>");
        }
        System.out.println("same schema and hint");
        Schema shared = f.newSchema();
        for (String mode : new String[]{"strict", "skip"}) {
            h.mode = mode;
            v = shared.newValidator();
            v.setResourceResolver(h);
            check(v, "", "strict".equals(mode) ? a : a.replace(">1<", ">bad<"));
        }
        for (String mode : new String[]{"local", "localExplicit", "localNamed", "baseLocal", "baseWildcard"}) {
            h.mode = mode;
            System.out.println(mode);
            for (String text : new String[]{"42", "bad"}) {
                v = f.newSchema().newValidator();
                v.setResourceResolver(h);
                String child = "<n xmlns='urn:a' i:schemaLocation='urn:a a.xsd'>" + text + "</n>";
                check(v, "", mode.equals("baseWildcard") ? child : "<box xmlns=''>" + child + "</box>");
            }
        }
    }
}

import java.io.*;
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.transform.dom.DOMSource;
import javax.xml.transform.sax.SAXSource;
import javax.xml.transform.stream.StreamResult;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.bootstrap.DOMImplementationRegistry;
import org.w3c.dom.ls.*;
import org.xml.sax.InputSource;
import org.xml.sax.SAXParseException;

public class XmlValidationDynamicProbe implements LSResourceResolver {
    final DOMImplementationLS dom;
    XmlValidationDynamicProbe() throws Exception {
        dom = (DOMImplementationLS)DOMImplementationRegistry.newInstance().getDOMImplementation("LS");
    }
    public LSInput resolveResource(String type, String ns, String pub, String sys, String base) {
        System.out.println("request " + type + "/" + ns + "/" + pub + "/" + sys + "/" + base);
        if (sys != null && sys.endsWith("fail.xsd")) throw new IllegalStateException("resolver failed");
        LSInput input = dom.createLSInput();
        String header = "<xs:schema xmlns:xs='http://www.w3.org/2001/XMLSchema' "
            + (ns == null ? "" : "targetNamespace='" + ns + "'") + ">";
        String body = sys != null && sys.endsWith("main.xsd") ? "<xs:include schemaLocation='item.xsd'/>"
            : "<xs:element name='n' type='xs:integer'/>";
        input.setStringData(header + body + "</xs:schema>");
        if (sys != null) input.setSystemId("file:/lib/" + sys.substring(sys.lastIndexOf('/') + 1));
        return input;
    }
    static void check(Validator v, String name, String hint, String text) throws Exception {
        String xml = "<n xmlns:i='http://www.w3.org/2001/XMLSchema-instance' "
            + (name == null ? "" : "xmlns='" + name + "' ") + hint + ">" + text + "</n>";
        try {
            v.validate(new StreamSource(new StringReader(xml), "file:/doc/input.xml"));
            System.out.println("valid");
        } catch (SAXParseException e) {
            System.out.println("invalid");
        } catch (IllegalStateException e) {
            System.out.println(e.getMessage());
        }
    }
    static void handler(SchemaFactory f, LSResourceResolver resolver) throws Exception {
        ValidatorHandler h = f.newSchema().newValidatorHandler();
        h.setResourceResolver(resolver);
        String xsi = XMLConstants.W3C_XML_SCHEMA_INSTANCE_NS_URI;
        org.xml.sax.helpers.AttributesImpl attrs = new org.xml.sax.helpers.AttributesImpl();
        attrs.addAttribute(xsi, "schemaLocation", "i:schemaLocation", "CDATA", "urn:handler main.xsd");
        for (String value : new String[] {"23", "xx", "8"}) {
            org.xml.sax.helpers.LocatorImpl locator = new org.xml.sax.helpers.LocatorImpl();
            locator.setSystemId("file:/doc/events.xml");
            locator.setLineNumber(12);
            h.setDocumentLocator(locator);
            h.startDocument();
            h.startPrefixMapping("i", xsi);
            h.startPrefixMapping("p", "urn:handler");
            h.startElement("urn:handler", "n", "p:n", attrs);
            h.characters(value.toCharArray(), 0, value.length());
            try {
                h.endElement("urn:handler", "n", "p:n");
                h.endPrefixMapping("p");
                h.endPrefixMapping("i");
                h.endDocument();
                System.out.println("handler valid");
            } catch (SAXParseException e) {
                System.out.println("handler invalid " + e.getSystemId() + " " + e.getLineNumber());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        XmlValidationDynamicProbe h = new XmlValidationDynamicProbe();
        handler(f, h);
        Schema schema = f.newSchema();
        Validator v = schema.newValidator();
        v.setResourceResolver(h);
        check(v, "urn:item", "i:schemaLocation='urn:other unused.xsd urn:item main.xsd'", "7");
        check(v, "urn:item", "", "bad");
        check(v, null, "i:noNamespaceSchemaLocation='plain.xsd'", "9");
        check(v, "urn:other", "", "3");
        check(v, "urn:fail", "i:schemaLocation='urn:fail fail.xsd'", "5");
        String template = "<n xmlns='urn:source' xmlns:i='http://www.w3.org/2001/XMLSchema-instance'"
            + " i:schemaLocation='urn:source n.xsd'>123</n>";
        DocumentBuilderFactory db = DocumentBuilderFactory.newInstance();
        db.setNamespaceAware(true);
        for (String source : new String[]{"dom", "sax", "stream"}) {
            Validator fresh = f.newSchema().newValidator();
            fresh.setResourceResolver(h);
            InputSource input = new InputSource(new StringReader(template));
            String uri = "file:/doc/" + source + ".xml";
            input.setSystemId(uri);
            if ("dom".equals(source)) {
                fresh.validate(new DOMSource(db.newDocumentBuilder().parse(input), uri));
            } else if ("sax".equals(source)) {
                fresh.validate(new SAXSource(input));
            } else {
                StringWriter output = new StringWriter();
                fresh.validate(new StreamSource(new StringReader(template), uri), new StreamResult(output));
                System.out.println(output.toString().contains(">123</n>"));
            }
        }
        v.reset();
        System.out.println(v.getResourceResolver() == null);
        check(v, "urn:item", "", "1");
        check(schema.newValidator(), "urn:item", "", "4");
        check(f.newSchema().newValidator(), "urn:item", "", "4");
    }
}

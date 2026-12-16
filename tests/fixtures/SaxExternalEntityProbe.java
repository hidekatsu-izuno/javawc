import java.io.*;
import javax.xml.XMLConstants;
import javax.xml.parsers.SAXParserFactory;
import javax.xml.transform.sax.SAXSource;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.bootstrap.DOMImplementationRegistry;
import org.w3c.dom.ls.*;
import org.xml.sax.*;
import org.xml.sax.ext.*;

public class SaxExternalEntityProbe extends DefaultHandler2 {
    static final String BASE = "https://example.invalid/docs/main.xml";
    static final String DOC = "<?xml version='1.0'?><!-- <!DOCTYPE skip> --><?pi data?>"
        + "<!DOCTYPE r SYSTEM 'main.dtd'><r>&part;</r>";
    static final String DTD = "<!ELEMENT r (#PCDATA)><!ATTLIST r unit CDATA 'kg'>"
        + "<!ENTITY part SYSTEM 'part.txt'><!ENTITY unused SYSTEM 'missing'>";
    static InputSource input(String xml, String id) {
        InputSource in = new InputSource(new StringReader(xml));
        in.setSystemId(id);
        return in;
    }
    static XMLReader reader(boolean validate) throws Exception {
        SAXParserFactory f = SAXParserFactory.newInstance();
        f.setNamespaceAware(true);
        f.setValidating(validate);
        return f.newSAXParser().getXMLReader();
    }
    StringBuilder text = new StringBuilder();
    public InputSource resolveEntity(String name, String pub, String base, String sys) throws SAXException {
        System.out.println(pub + "/" + base + "/" + sys);
        if ("main.dtd".equals(sys)) return input(DTD, "https://static.invalid/schema/main.dtd");
        if ("anonymous.dtd".equals(sys)) return input(DTD, null);
        if ("part.txt".equals(sys)) {
            InputSource in = new InputSource(new ByteArrayInputStream(new byte[]{(byte)0x82,(byte)0xa0}));
            in.setEncoding("Shift_JIS");
            return in;
        }
        if ("decl.dtd".equals(sys)) return input("<!ENTITY part SYSTEM 'part.txt'>", null);
        if ("cycle".equals(sys)) return input("&part;", null);
        throw new SAXException("resolver failure");
    }
    public void startElement(String uri, String local, String q, Attributes attrs) {
        System.out.println(q + "/" + attrs.getValue("unit"));
    }
    public void characters(char[] c, int start, int n) { text.append(c,start,n); }
    public void endDocument() {
        System.out.println("text=" + text);
        text.setLength(0);
    }
    public void error(SAXParseException e) { System.out.println("validation error"); }
    public static void main(String[] args) throws Exception {
        SaxExternalEntityProbe handler = new SaxExternalEntityProbe();
        for (boolean validate : new boolean[]{false,true}) {
            XMLReader r = reader(validate);
            r.setContentHandler(handler);
            r.setEntityResolver(handler);
            r.setErrorHandler(handler);
            r.parse(input(DOC,BASE));
            if (validate) continue;
            r.parse(input(DOC.replace("main.dtd", "anonymous.dtd"),BASE));
            r.parse(input(DOC.replace("&part;", "<!-- &unused; --><?test &unused;?>"
                + "<![CDATA[&unused;]]>&amp;&part;"), BASE));
            r.parse(input("<!DOCTYPE r [<!ENTITY % decl SYSTEM 'decl.dtd'>%decl;]><r>&part;</r>", BASE));
            try {
                r.parse(input("<!DOCTYPE r SYSTEM 'reject'><r/>",BASE));
            } catch (SAXException e) { System.out.println(e.getMessage()); }
            try {
                r.parse(input("<!DOCTYPE r [<!ENTITY part SYSTEM 'cycle'>]><r>&part;</r>",BASE));
            } catch (SAXParseException e) { System.out.println("cycle rejected"); }
            try {
                r.parse(input("<!DOCTYPE r [<!ENTITY part SYSTEM 'part.txt'>]><r unit='&part;'/>",BASE));
            } catch (SAXParseException e) { System.out.println("attribute rejected"); }
            r.parse(input("<r>ok</r>", BASE));
        }
        SchemaFactory f = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        Validator v = f.newSchema(new StreamSource(new StringReader(
            "<s:schema xmlns:s='http://www.w3.org/2001/XMLSchema'><s:element name='r'>"
            + "<s:complexType><s:simpleContent><s:extension base='s:integer'>"
            + "<s:attribute name='unit' use='required'/></s:extension></s:simpleContent>"
            + "</s:complexType></s:element></s:schema>"))).newValidator();
        DOMImplementationLS dom = (DOMImplementationLS) DOMImplementationRegistry.newInstance()
            .getDOMImplementation("LS");
        v.setResourceResolver((type, ns, pub, sys, base) -> {
            System.out.println(type + "/" + sys + "/" + base);
            LSInput response = dom.createLSInput();
            response.setStringData("main.dtd".equals(sys) ? DTD : "17");
            return response;
        });
        v.validate(new SAXSource(reader(false),input(DOC, BASE)));
        System.out.println("validated");
    }
}

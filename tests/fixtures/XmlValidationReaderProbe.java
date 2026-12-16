import java.io.*;
import javax.xml.XMLConstants;
import javax.xml.parsers.SAXParserFactory;
import javax.xml.transform.sax.*;
import javax.xml.validation.*;
import org.xml.sax.*;
import org.xml.sax.helpers.*;

public class XmlValidationReaderProbe {
    static final String XSD = "<s:schema xmlns:s='http://www.w3.org/2001/XMLSchema' targetNamespace='urn:a'>"
        + "<s:element name='n'><s:complexType><s:simpleContent><s:extension base='s:integer'>"
        + "<s:attribute name='unit' use='required'/></s:extension></s:simpleContent></s:complexType>"
        + "</s:element></s:schema>";

    static XMLReader reader() throws Exception {
        SAXParserFactory f = SAXParserFactory.newInstance();
        f.setNamespaceAware(true);
        return f.newSAXParser().getXMLReader();
    }

    static class Filter extends XMLFilterImpl {
        final String value;
        Filter(String value) throws Exception {
            super(reader());
            this.value = value;
        }
        public void characters(char[] chars, int start, int length) throws SAXException {
            super.characters(("!" + value + "!").toCharArray(), 1, value.length());
        }
    }

    static class Synthetic extends XMLFilterImpl {
        public void parse(InputSource input) throws SAXException, IOException {
            String id = input.getSystemId();
            if ("io".equals(id)) throw new IOException("read failure");
            if ("sax".equals(id)) throw new SAXException("parse failure");
            if ("diagnostic".equals(id))
                error(new SAXParseException("reader diagnostic", null, "reader.xml", 4, 9));
            startDocument();
            startPrefixMapping("a", "urn:a");
            AttributesImpl attrs = new AttributesImpl();
            attrs.addAttribute("", "unit", "unit", "CDATA", "kg");
            startElement("urn:a", "n", "a:n", attrs);
            if ("split".equals(id)) {
                char[] pair = Character.toChars(0x20000);
                characters(pair, 0, 1);
                characters(pair, 1, 1);
            } else {
                characters("25".toCharArray(), 0, 2);
            }
            endElement("urn:a", "n", "a:n");
            endPrefixMapping("a");
            endDocument();
        }
    }

    static class Sink extends DefaultHandler {
        StringBuilder text = new StringBuilder();
        public void startPrefixMapping(String p, String uri) { System.out.println(p + "=" + uri); }
        public void startElement(String uri, String local, String q, Attributes a) {
            System.out.println(uri + "/" + local + "/" + q + "/" + a.getValue("unit"));
        }
        public void characters(char[] text, int pos, int len) { this.text.append(text, pos, len); }
        public void endDocument() { System.out.println(text.toString()); }
        public void error(SAXParseException e) {
            System.out.println(e.getMessage() + "/" + e.getSystemId() + "/" + e.getLineNumber());
        }
    }

    static SAXSource source(String input, String replacement) throws Exception {
        String xml = "<a:n xmlns:a='urn:a' unit='個'>" + input + "</a:n>";
        return new SAXSource(new Filter(replacement), new InputSource(new StringReader(xml)));
    }

    public static void main(String[] args) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        Validator v = f.newSchema(new SAXSource(reader(), new InputSource(new StringReader(XSD)))).newValidator();
        v.validate(source("bad", "17"), new SAXResult(new Sink()));
        try {
            v.validate(source("4", "bad"));
        } catch (SAXParseException ex) {
            System.out.println("invalid filtered value");
        }
        for (String id : new String[]{"io", "sax", "synthetic", "diagnostic"}) {
            try {
                v.validate(new SAXSource(new Synthetic(), new InputSource(id)), new SAXResult(new Sink()));
            } catch (IOException | SAXException ex) {
                System.out.println(ex.getClass().getName() + "/" + ex.getMessage());
            }
        }
        v.setErrorHandler(new Sink());
        v.validate(new SAXSource(new Synthetic(), new InputSource("diagnostic")));
        Validator text = f.newSchema(new SAXSource(reader(), new InputSource(
            new StringReader(XSD.replace("s:integer", "s:string"))))).newValidator();
        text.validate(new SAXSource(new Synthetic(), new InputSource("split")), new SAXResult(new Sink()));
    }
}

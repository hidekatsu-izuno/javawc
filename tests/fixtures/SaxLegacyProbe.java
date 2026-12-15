import java.io.StringReader;
import javax.xml.parsers.SAXParserFactory;
import org.xml.sax.*;
import org.xml.sax.helpers.*;

@SuppressWarnings("deprecation")
public class SaxLegacyProbe {
    private static InputSource source() {
        return new InputSource(new StringReader("<p:a xmlns:p='urn:p' id='42'><p:b/></p:a>"));
    }

    static class Old extends HandlerBase {
        public void startDocument() { System.out.println("start"); }
        public void startElement(String name, AttributeList a) {
            System.out.println(name + "/" + a.getLength() + "/" + a.getValue("id"));
            for (int i = 0; i < a.getLength(); i++) {
                String key = a.getName(i);
                System.out.println(key + "=" + a.getValue(i) + ":" + a.getType(i) + ":" + a.getType(key));
            }
        }
        public void endElement(String name) { System.out.println("/" + name); }
        public void endDocument() { System.out.println("end"); }
    }

    public static void main(String[] args) throws Exception {
        Exception cause = new Exception("nested");
        System.out.println((new SAXException(cause).getException() == cause) + ":"
                + new SAXException("outer", cause).getMessage());
        Old old = new Old();
        javax.xml.parsers.SAXParser parser = SAXParserFactory.newInstance().newSAXParser();
        parser.parse(source(), old);
        parser.reset();
        Parser p = parser.getParser();
        p.setLocale(java.util.Locale.JAPAN);
        System.out.println(parser.getXMLReader().getProperty("http://apache.org/xml/properties/locale"));
        p.setDocumentHandler(old);
        p.parse(source());
        XMLReaderAdapter legacy = new XMLReaderAdapter();
        legacy.setDocumentHandler(old);
        legacy.parse(source());
        ParserAdapter modern = new ParserAdapter(p);
        modern.setContentHandler(new DefaultHandler() {
            public void startPrefixMapping(String prefix, String uri) {
                System.out.println("+" + prefix + ":" + uri);
            }
            public void startElement(String uri, String local, String q, Attributes a) {
                System.out.println(uri + ":" + local + ":" + q + ":" + a.getLength() + ":" + a.getValue("id"));
            }
            public void endPrefixMapping(String prefix) { System.out.println("-" + prefix); }
        });
        modern.parse(source());
        modern.setFeature("http://xml.org/sax/features/namespaces", false);
        System.out.println(modern.getFeature("http://xml.org/sax/features/namespace-prefixes"));
        modern.parse(source());
        try { old.fatalError(new SAXParseException("fatal", null)); }
        catch (SAXParseException e) { System.out.println(e.getMessage()); }
        System.out.println(ParserFactory.makeParser(XMLReaderAdapter.class.getName()) instanceof XMLReaderAdapter);
    }
}

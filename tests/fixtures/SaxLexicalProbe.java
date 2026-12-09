import java.io.StringReader;
import javax.xml.parsers.SAXParser;
import javax.xml.parsers.SAXParserFactory;
import org.xml.sax.Attributes;
import org.xml.sax.InputSource;
import org.xml.sax.SAXException;
import org.xml.sax.SAXNotRecognizedException;
import org.xml.sax.SAXNotSupportedException;
import org.xml.sax.XMLReader;
import org.xml.sax.ext.DeclHandler;
import org.xml.sax.ext.DefaultHandler2;
import org.xml.sax.ext.EntityResolver2;
import org.xml.sax.ext.LexicalHandler;
import org.xml.sax.helpers.DefaultHandler;

public final class SaxLexicalProbe {
    private static final String LEXICAL = "http://xml.org/sax/properties/lexical-handler";

    private static class Handler extends DefaultHandler2 {
        public void startDocument() { System.out.println("start document"); }
        public void endDocument() { System.out.println("end document"); }

        public void startElement(String uri, String local, String qualified, Attributes attributes) {
            System.out.println("start " + qualified);
        }

        public void endElement(String uri, String local, String qualified) {
            System.out.println("end " + qualified);
        }

        public void startCDATA() { System.out.println("start CDATA"); }
        public void endCDATA() { System.out.println("end CDATA"); }

        public void characters(char[] text, int start, int length) {
            System.out.println("text " + new String(text, start, length));
        }

        public void comment(char[] text, int start, int length) throws SAXException {
            System.out.println("comment " + new String(text, start, length) + " " + length);
        }
    }

    private static final class ClosingReader extends StringReader {
        boolean closed;

        ClosingReader(String text) { super(text); }

        public void close() {
            closed = true;
            super.close();
        }
    }

    private static InputSource xml(String text) {
        return new InputSource(new StringReader(text));
    }

    public static void main(String[] args) throws Exception {
        SAXParser parser = SAXParserFactory.newInstance().newSAXParser();
        XMLReader reader = parser.getXMLReader();
        System.out.println("default " + (reader.getProperty(LEXICAL) == null));

        Handler handler = new Handler();
        parser.setProperty(new String(LEXICAL), handler);
        Object registered = reader.getProperty(LEXICAL);
        System.out.println("registration " + (registered == handler)
                + " " + (registered instanceof LexicalHandler)
                + " " + (registered instanceof DeclHandler)
                + " " + (registered instanceof EntityResolver2));

        try {
            reader.setProperty(LEXICAL, new DefaultHandler());
        } catch (SAXNotSupportedException error) {
            System.out.println("rejected " + (reader.getProperty(LEXICAL) == handler));
        }
        try {
            parser.getProperty("http://example.test/unknown");
        } catch (SAXNotRecognizedException error) {
            System.out.println("unknown property");
        }

        parser.parse(xml("<!--pre--><r>A<![CDATA[😀]]><![CDATA[]]><!--中😀-->Z</r><!--post-->"), handler);
        reader.setContentHandler(null);
        reader.parse(xml("<r><!--lexical only--></r>"));

        parser.setProperty(LEXICAL, null);
        System.out.println("cleared " + (parser.getProperty(LEXICAL) == null));
        reader.setContentHandler(new DefaultHandler() {
            public void startDocument() throws SAXException { reader.setProperty(LEXICAL, handler); }
        });
        reader.parse(xml("<r><!--registered during parsing--></r>"));

        SAXException marker = new SAXException("abort");
        reader.setContentHandler(null);
        reader.setProperty(LEXICAL, new Handler() {
            public void comment(char[] text, int start, int length) throws SAXException { throw marker; }
        });
        ClosingReader source = new ClosingReader("<r><!--abort--></r>");
        try {
            reader.parse(new InputSource(source));
        } catch (SAXException error) {
            System.out.println("abort " + (error == marker) + " " + source.closed);
        }

        InputSource redirected = xml("<r/>");
        DefaultHandler2 resolver = new DefaultHandler2() {
            public InputSource resolveEntity(String name, String publicId, String base, String systemId) {
                boolean matches = name == null && base == null
                        && "public".equals(publicId) && "file:/test.dtd".equals(systemId);
                return matches ? redirected : null;
            }
        };
        System.out.println("resolver " + (resolver.resolveEntity("public", "file:/test.dtd") == redirected));
    }
}

import java.io.StringReader;
import javax.xml.parsers.SAXParser;
import javax.xml.parsers.SAXParserFactory;
import org.xml.sax.Attributes;
import org.xml.sax.InputSource;
import org.xml.sax.SAXException;
import org.xml.sax.SAXParseException;
import org.xml.sax.XMLReader;
import org.xml.sax.helpers.DefaultHandler;

public final class SaxValidationProbe {
    private static final String VALIDATION = "http://xml.org/sax/features/validation";
    private static final String DTD =
            "<!DOCTYPE r [<!ELEMENT r ((a|b)+,c?)><!ELEMENT a EMPTY><!ELEMENT b EMPTY>"
            + "<!ELEMENT c (#PCDATA)><!ATTLIST r id CDATA #REQUIRED status CDATA #FIXED 'a&amp;b'>]>";

    private static final class Handler extends DefaultHandler {
        private final SAXException stop;

        Handler(SAXException stop) {
            this.stop = stop;
        }

        public void startElement(String uri, String local, String name, Attributes attributes) {
            System.out.println("start " + name + " " + attributes.getValue("id")
                    + " " + attributes.getValue("status"));
        }

        public void endElement(String uri, String local, String name) {
            System.out.println("end " + name);
        }

        public void ignorableWhitespace(char[] text, int start, int length) {
            System.out.println("space " + length);
        }

        public void characters(char[] text, int start, int length) {
            System.out.println("text " + new String(text, start, length));
        }

        public void error(SAXParseException error) throws SAXException {
            System.out.println("error " + error.getMessage());
            if (stop != null) {
                throw stop;
            }
        }

        public void endDocument() {
            System.out.println("end document");
        }
    }

    private static void flags(SAXParserFactory factory) throws Exception {
        SAXParser parser = factory.newSAXParser();
        System.out.println("factory " + factory.isValidating() + " " + factory.getFeature(VALIDATION));
        System.out.println("parser " + parser.isValidating() + " "
                + parser.getXMLReader().getFeature(VALIDATION));
        parser.getXMLReader().setFeature(VALIDATION, !parser.isValidating());
        System.out.println("updated " + parser.isValidating());
        parser.reset();
        System.out.println("reset " + parser.isValidating());
    }

    private static void parse(SAXParser parser, String label, String xml, boolean abort) throws Exception {
        System.out.println(label);
        XMLReader reader = parser.getXMLReader();
        SAXException expected = abort ? new SAXException("handler stops") : null;
        Handler handler = new Handler(expected);
        reader.setContentHandler(handler);
        reader.setErrorHandler(handler);
        try {
            reader.parse(new InputSource(new StringReader(xml)));
        } catch (SAXException error) {
            if (expected == null || error != expected) {
                throw error;
            }
            System.out.println(error.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        SAXParserFactory factory = SAXParserFactory.newInstance();
        flags(factory);
        factory.setValidating(true);
        flags(factory);
        factory.setFeature(VALIDATION, false);
        flags(factory);

        SAXParser readerOverride = factory.newSAXParser();
        readerOverride.getXMLReader().setFeature(VALIDATION, true);
        parse(readerOverride, "without grammar", "<r/>", false);
        readerOverride.reset();
        parse(readerOverride, "reset without grammar", "<r/>", false);

        factory.setFeature(VALIDATION, true);
        parse(factory.newSAXParser(), "content model", DTD
                + "<r id='42'><a/>\n<b/><a/><c>text</c></r>", false);
        parse(factory.newSAXParser(), "incomplete", DTD + "<r id='42'></r>", false);
        parse(factory.newSAXParser(), "defaults and errors", DTD + "<r status='other' extra='x'><b/></r>", false);
        parse(factory.newSAXParser(), "root mismatch", "<!DOCTYPE r [<!ELEMENT r EMPTY>]><other/>", false);
        parse(factory.newSAXParser(), "invalid mixed content",
                "<!DOCTYPE r [<!ELEMENT r (#PCDATA|a)*><!ELEMENT a EMPTY><!ELEMENT b EMPTY>]>"
                + "<r>abc<b/></r>", false);
        parse(factory.newSAXParser(), "empty content", "<!DOCTYPE r [<!ELEMENT r EMPTY>]>"
                + "<r><!--comment--><?target data?><![CDATA[]]></r>", false);
        parse(factory.newSAXParser(), "stop on error", DTD + "<r><a/></r>", true);
    }
}

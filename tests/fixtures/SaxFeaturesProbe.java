import java.io.StringReader;
import javax.xml.parsers.SAXParser;
import javax.xml.parsers.SAXParserFactory;
import org.xml.sax.Attributes;
import org.xml.sax.InputSource;
import org.xml.sax.SAXException;
import org.xml.sax.SAXNotRecognizedException;
import org.xml.sax.XMLReader;
import org.xml.sax.ext.DefaultHandler2;
import org.xml.sax.helpers.DefaultHandler;

public final class SaxFeaturesProbe {
    private static final String FEATURE = "http://xml.org/sax/features/";
    private static final String NAMESPACES = FEATURE + "namespaces";
    private static final String PREFIXES = FEATURE + "namespace-prefixes";
    private static final String XMLNS_URIS = FEATURE + "xmlns-uris";
    private static final String XMLNS = "http://www.w3.org/2000/xmlns/";
    private static final String LEXICAL = "http://xml.org/sax/properties/lexical-handler";
    private static final String XML = "<p:r xmlns:p='urn:p' p:a='value' xmlns='urn:d' plain='raw'"
            + " xmlns:xml='http://www.w3.org/XML/1998/namespace'/>";

    private static void attributes(Attributes attributes, String name) {
        int index = attributes.getIndex(name);
        if (index >= 0) {
            System.out.println("attribute [" + attributes.getURI(index) + "]["
                    + attributes.getLocalName(index) + "][" + attributes.getQName(index)
                    + "] " + attributes.getValue(index));
        }
    }

    private static void parse(SAXParser parser, String label, final boolean flipNamespaces) throws Exception {
        final XMLReader reader = parser.getXMLReader();
        System.out.println(label + " " + parser.isNamespaceAware() + " "
                + reader.getFeature(PREFIXES) + " " + reader.getFeature(XMLNS_URIS));
        reader.setContentHandler(new DefaultHandler() {
            public void startDocument() throws SAXException {
                if (flipNamespaces) {
                    reader.setFeature(NAMESPACES, !reader.getFeature(NAMESPACES));
                    System.out.println("new feature " + reader.getFeature(NAMESPACES));
                }
            }

            public void startPrefixMapping(String prefix, String uri) {
                System.out.println("prefix [" + prefix + "] " + uri);
            }

            public void endPrefixMapping(String prefix) { System.out.println("end prefix [" + prefix + "]"); }

            public void startElement(String uri, String local, String qualified, Attributes attrs) {
                System.out.println("start [" + uri + "][" + local + "][" + qualified + "] "
                        + attrs.getLength() + " " + attrs.getValue(XMLNS, "p"));
                attributes(attrs, "xmlns:p");
                attributes(attrs, "p:a");
                attributes(attrs, "xmlns");
                attributes(attrs, "plain");
                attributes(attrs, "xmlns:xml");
            }

            public void endElement(String uri, String local, String qualified) {
                System.out.println("end [" + uri + "][" + local + "][" + qualified + "]");
            }
        });
        reader.parse(new InputSource(new StringReader(XML)));
    }

    public static void main(String[] args) throws Exception {
        SAXParserFactory factory = SAXParserFactory.newInstance();
        System.out.println("factory defaults " + factory.isNamespaceAware() + " "
                + factory.getFeature(NAMESPACES) + " " + factory.getFeature(PREFIXES));
        SAXParser raw = factory.newSAXParser();
        factory.setNamespaceAware(true);
        System.out.println("implicit prefix " + factory.getFeature(PREFIXES));
        factory.setFeature(new String(PREFIXES), true);
        factory.setFeature(XMLNS_URIS, true);
        factory.setFeature(NAMESPACES, false);
        System.out.println("factory feature " + factory.isNamespaceAware() + " " + factory.getFeature(PREFIXES));
        factory.setNamespaceAware(true);
        SAXParser parser = factory.newSAXParser();
        XMLReader reader = parser.getXMLReader();
        factory.setFeature(PREFIXES, false);
        System.out.println("separate parsers " + reader.getFeature(PREFIXES) + " "
                + factory.newSAXParser().getXMLReader().getFeature(PREFIXES));

        parse(parser, "expanded declarations", false);
        reader.setFeature(XMLNS_URIS, false);
        parse(parser, "unqualified declarations", false);
        reader.setFeature(PREFIXES, false);
        parse(parser, "hidden declarations", false);
        reader.setFeature(NAMESPACES, false);
        parse(parser, "disabled namespaces and prefixes", false);
        parse(raw, "raw parser", false);
        parse(raw, "enable during parsing", true);

        reader.setFeature(NAMESPACES, true);
        reader.setFeature(PREFIXES, true);
        parse(parser, "disable during parsing", true);
        System.out.println("reader namespace " + parser.isNamespaceAware());

        try {
            factory.setFeature(FEATURE + "does-not-exist", true);
        } catch (SAXNotRecognizedException expected) {
            System.out.println("unknown factory feature");
        }
        try {
            reader.getFeature(FEATURE + "does-not-exist");
        } catch (SAXNotRecognizedException expected) {
            System.out.println("unknown reader feature");
        }
        try {
            reader.getFeature(null);
        } catch (NullPointerException expected) {
            System.out.println("null feature");
        }

        DefaultHandler2 handler = new DefaultHandler2();
        reader.setEntityResolver(handler);
        reader.setErrorHandler(handler);
        reader.setDTDHandler(handler);
        reader.setProperty(LEXICAL, handler);
        parser.reset();
        System.out.println("reset handlers " + (reader == parser.getXMLReader()) + " "
                + (reader.getContentHandler() == null) + " " + (reader.getDTDHandler() == null) + " "
                + (reader.getEntityResolver() == null) + " " + (reader.getErrorHandler() == null) + " "
                + (reader.getProperty(LEXICAL) == null));
        parse(parser, "reset features", false);
    }
}

import java.io.ByteArrayInputStream;
import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Document;
import org.w3c.dom.Node;
import org.w3c.dom.NodeList;
import org.xml.sax.InputSource;

public class DomBuilderOptionsProbe {
    private static final String XML = "<x:r xmlns:x='urn:test'>a<![CDATA[b]]><!--note-->c<![CDATA[d]]>e</x:r>";

    static void describe(Document doc) {
        Node root = doc.getDocumentElement();
        System.out.println(root.getNamespaceURI());
        NodeList children = root.getChildNodes();
        System.out.println(children.getLength());
        for (int i = 0; i < children.getLength(); i++) {
            Node child = children.item(i);
            System.out.println(child.getNodeType() + ":" + child.getNodeValue());
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(XMLConstants.class.getField("XML_NS_URI").get(null));
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        try {
            factory.getFeature("urn:missing");
        } catch (javax.xml.parsers.ParserConfigurationException expected) {
            System.out.println("unknown feature");
        }
        Exception cause = new Exception("bad provider");
        javax.xml.parsers.FactoryConfigurationError error =
                new javax.xml.parsers.FactoryConfigurationError(cause, "provider");
        System.out.println(error.getMessage() + ":" + (error.getCause() == cause)
                + ":" + (error.getException() == cause));
        DocumentBuilder original = factory.newDocumentBuilder();
        String language = "http://java.sun.com/xml/jaxp/properties/schemaLanguage";
        factory.setAttribute(language, XMLConstants.W3C_XML_SCHEMA_NS_URI);
        System.out.println("schema language " + factory.getAttribute(language));
        factory.setAttribute(language, null);
        factory.setValidating(true);
        factory.setIgnoringElementContentWhitespace(true);
        DocumentBuilder validating = factory.newDocumentBuilder();
        factory.setValidating(false);
        factory.setIgnoringElementContentWhitespace(false);
        System.out.println("validation " + original.isValidating() + ":" + validating.isValidating()
                + ":" + factory.isValidating() + ":" + factory.isIgnoringElementContentWhitespace());
        String dtd = "<!DOCTYPE r [<!ELEMENT r (a,b)><!ELEMENT a (#PCDATA)><!ELEMENT b EMPTY>]>"
                + "<r> <a>  </a> <b/> </r>";
        for (DocumentBuilder b : new DocumentBuilder[] {original, validating}) {
            Node r = b.parse(new InputSource(new StringReader(dtd))).getDocumentElement();
            if (r.getFirstChild() instanceof org.w3c.dom.Text) {
                org.w3c.dom.Text first = (org.w3c.dom.Text) r.getFirstChild();
                System.out.println("ignorable " + first.isElementContentWhitespace()
                        + ":" + first.getTextContent().length()
                        + ":" + ((org.w3c.dom.Text) first.cloneNode(false)).isElementContentWhitespace());
            }
            System.out.println("spaces " + r.getChildNodes().getLength() + ":" + r.getTextContent().length());
        }
        factory.setNamespaceAware(true);
        for (int mask : new int[] {1, 3, 2, 0}) {
            factory.setIgnoringComments((mask & 1) != 0);
            factory.setCoalescing((mask & 2) != 0);
            DocumentBuilder parser = factory.newDocumentBuilder();
            System.out.println(factory.isCoalescing() + ":" + factory.isIgnoringComments()
                    + ":" + factory.isNamespaceAware() + ":" + parser.isNamespaceAware());
            describe(parser.parse(new ByteArrayInputStream(XML.getBytes("UTF-8"))));
            describe(parser.parse(new InputSource(new StringReader(XML))));
        }
        for (String feature : new String[] {"http://xml.org/sax/features/namespaces",
                "http://apache.org/xml/features/include-comments",
                "http://apache.org/xml/features/create-cdata-nodes"}) {
            System.out.println(factory.getFeature(feature));
            factory.setFeature(feature, false);
            System.out.println(factory.getFeature(feature));
        }
        describe(factory.newDocumentBuilder().parse(new InputSource(new StringReader(XML))));
        describe(original.parse(new InputSource(new StringReader(XML))));
    }
}

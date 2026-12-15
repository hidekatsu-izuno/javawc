import java.io.StringReader;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.parsers.SAXParserFactory;
import org.w3c.dom.Element;
import org.w3c.dom.ls.*;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;

public class DomAttributeEntityProbe extends DefaultHandler {
    static final String DTD = "<!DOCTYPE r [<!ELEMENT r EMPTY>"
            + "<!ENTITY word 'one&#x9; two &amp; &lt; X'>"
            + "<!ENTITY pair '[&word;|&word;]'>"
            + "<!ATTLIST r a CDATA 'start&#x9;&pair;' b CDATA #FIXED '&word;' c CDATA 'last'>";
    static final String XML = DTD + "]><r/>";

    public void startElement(String uri, String local, String name, Attributes attrs) {
        System.out.println("SAX " + attrs.getValue("a") + "/" + attrs.getValue("b") + "/" + attrs.getValue("c"));
    }

    static void inspect(Element root) {
        System.out.println(root.getAttribute("a") + "/" + root.getAttribute("b") + "/" + root.getAttribute("c"));
        root.setAttribute("a", "override");
        root.removeAttribute("a");
        System.out.println(root.getAttribute("a") + "/" + root.getAttributeNode("a").getSpecified());
    }

    public static void main(String[] args) throws Exception {
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        inspect(factory.newDocumentBuilder().parse(new InputSource(new StringReader(XML))).getDocumentElement());
        DOMImplementationLS ls = (DOMImplementationLS)factory.newDocumentBuilder().getDOMImplementation();
        LSInput input = ls.createLSInput();
        input.setStringData(DTD + "<!ATTLIST r tokens NMTOKENS '  &word;  '>]><r a='explicit'/>");
        Element root = ls.createLSParser(DOMImplementationLS.MODE_SYNCHRONOUS, null).parse(input).getDocumentElement();
        inspect(root);
        System.out.println(root.getAttribute("tokens"));

        SAXParserFactory sax = SAXParserFactory.newInstance();
        sax.setValidating(true);
        XMLReader reader = sax.newSAXParser().getXMLReader();
        reader.setContentHandler(new DomAttributeEntityProbe());
        reader.parse(new InputSource(new StringReader(XML)));

        for (String entity : new String[]{"", "<!ENTITY bad '&bad;'>", "<!ENTITY bad 'a<b'>",
                "<!ENTITY bad SYSTEM 'urn:unavailable'>"}) {
            String xml = "<!DOCTYPE r [" + entity + "<!ATTLIST r a CDATA '&bad;'>]><r/>";
            try {
                factory.newDocumentBuilder().parse(new InputSource(new StringReader(xml)));
                System.out.println("accepted");
            } catch (SAXException expected) {
                System.out.println("invalid default");
            }
            input.setStringData(xml);
            try {
                ls.createLSParser(DOMImplementationLS.MODE_SYNCHRONOUS, null).parse(input);
                System.out.println("accepted");
            } catch (LSException expected) {
                System.out.println("invalid LS default");
            }
        }
    }
}

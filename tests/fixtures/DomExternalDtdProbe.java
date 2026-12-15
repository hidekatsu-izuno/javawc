import java.io.ByteArrayInputStream;
import java.io.StringReader;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.xml.sax.*;
import org.xml.sax.ext.DefaultHandler2;

public class DomExternalDtdProbe {
    static final String BASE = "https://example.invalid/docs/book.xml";
    static final String XML = "<!DOCTYPE book PUBLIC '-//Example//DTD Book//EN' 'types/book.dtd' "
        + "[<!ATTLIST book priority CDATA 'internal'>]><book id=' isbn '>&title;</book>";
    static final String DTD = "<!ELEMENT book (#PCDATA)><!ENTITY title 'Hello &amp; world'>"
        + "<!ATTLIST book id ID #REQUIRED priority CDATA 'external' tag NMTOKENS ' a   b ' "
        + "label CDATA '&title;'><!NOTATION text SYSTEM 'plain.txt'>";

    static InputSource input(String data) {
        InputSource src = new InputSource(new StringReader(data));
        src.setSystemId(BASE);
        return src;
    }

    static void inspect(Document doc) {
        Element e = doc.getDocumentElement();
        System.out.println(e.getTextContent() + "/" + e.getAttribute("priority") + "/"
                + e.getAttribute("tag") + "/" + e.getAttribute("label"));
        System.out.println((doc.getElementById("isbn") == e) + "/"
                + e.getAttributeNode("id").getSchemaTypeInfo().getTypeName() + "/"
                + e.getAttributeNode("label").getSpecified());
        e.setAttribute("label","changed");
        e.removeAttribute("label");
        System.out.println(e.getAttribute("label") + "/" + doc.createElement("book").getAttribute("tag"));
        DocumentType t = doc.getDoctype();
        System.out.println(t.getSystemId() + "/" + t.getPublicId() + "/" + t.getEntities().getLength()
                + "/" + t.getNotations().getLength() + "/" + t.getInternalSubset().contains("label"));
    }

    public static void main(String[] args) throws Exception {
        DocumentBuilder b = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        b.setEntityResolver((pub, sys) -> {
            System.out.println("resolve " + pub + " " + sys);
            return new InputSource(new StringReader(DTD));
        });
        inspect(b.parse(input(XML)));
        inspect(b.parse(new ByteArrayInputStream(XML.getBytes("UTF-8")), BASE));
        b.setEntityResolver(new DefaultHandler2() {
            public InputSource resolveEntity(String name, String pub, String base, String sys) {
                System.out.println("resolve2 " + name + " " + pub + " " + base + " " + sys);
                return new InputSource(new ByteArrayInputStream(DTD.getBytes()));
            }
        });
        inspect(b.parse(input(XML)));
        b.setEntityResolver((pub, sys) -> {
            System.out.println("stream " + pub + " " + sys);
            return new InputSource(new StringReader("<!ATTLIST r lang CDATA 'en'>"));
        });
        Document d = b.parse(new ByteArrayInputStream("<!DOCTYPE r SYSTEM 'urn:test:book'><r/>".getBytes()));
        System.out.println(d.getDocumentElement().getAttribute("lang") + "/" + d.getDoctype().getInternalSubset());
        b.setEntityResolver((pub, sys) -> {
            String declarations = "<!-- external --> <!ATTLIST r lang CDATA 'français'>";
            InputSource result = new InputSource(new ByteArrayInputStream(declarations.getBytes("ISO-8859-1")));
            result.setEncoding("ISO-8859-1");
            return result;
        });
        System.out.println(b.parse(input("<!DOCTYPE r SYSTEM 'urn:test:latin'><r/>"))
                .getDocumentElement().getAttribute("lang"));
        b.setEntityResolver((pub, sys) -> new InputSource(new StringReader("]><injected/>")));
        try {
            b.parse(input("<!DOCTYPE r SYSTEM 'urn:test:broken'><r/>"));
            System.out.println("accepted malformed subset");
        } catch (SAXException ex) {
            System.out.println("invalid subset");
        }
        b.setEntityResolver((pub, sys) -> { throw new SAXException("resolver stopped"); });
        try { b.parse(input(XML)); } catch (SAXException ex) { System.out.println(ex.getMessage()); }
        b.reset();
        System.out.println(b.parse(input("<ok/>")).getDocumentElement().getNodeName());
    }
}

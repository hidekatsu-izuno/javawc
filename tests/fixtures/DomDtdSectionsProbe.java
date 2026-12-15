import java.io.StringReader;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.xml.sax.InputSource;
import org.xml.sax.SAXException;

public class DomDtdSectionsProbe {
    static final String DTD = "<!ENTITY % mode 'IGNORE'>"
            + "<!ENTITY % common \"id ID #REQUIRED words NMTOKENS '  red   blue  '\">"
            + "<!ENTITY % word 'world'>"
            + "<!ENTITY % declarations \"<!ATTLIST r %common; flag CDATA 'yes'>\">"
            + "<![%mode;[ %declarations; <![INCLUDE["
            + "<!ENTITY hi 'hello %word;'>"
            + "<!ATTLIST r label CDATA '&hi;' literal CDATA '%word;'>"
            + "]]> ]]>"
            + "<![IGNORE[ bad ' %unknown; <![INCLUDE[ <!ATTLIST r hidden CDATA 'bad'> ]]> ]]>"
            + "<!ENTITY % extras \"<!ATTLIST r extra CDATA 'ok'>\">%extras;";
    static Document parse(String internal, String external, String body) throws Exception {
        DocumentBuilder b = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        if (external != null) {
            b.setEntityResolver((pub,sys) -> new InputSource(new StringReader(external)));
        }
        String xml = "<!DOCTYPE r" + (external == null ? "" : " SYSTEM 'urn:test:dtd'")
                + (internal == null ? "" : " [" + internal + "]") + ">" + body;
        return b.parse(new InputSource(new StringReader(xml)));
    }
    static void show(Document d) {
        Element e = d.getDocumentElement();
        System.out.println(e.getTextContent() + "/" + (e == d.getElementById("abc")) + "/"
                + e.getAttribute("words") + "/" + e.getAttribute("flag") + "/" + e.getAttribute("label")
                + "/" + e.getAttribute("literal") + "/" + e.hasAttribute("hidden") + "/" + e.getAttribute("extra"));
        System.out.println(d.getDoctype().getEntities().getLength() + "/" + (d.getDoctype().getInternalSubset() == null));
    }
    public static void main(String[] args) throws Exception {
        show(parse("<!ENTITY % mode 'INCLUDE'>", DTD, "<r id='abc'>&hi;</r>"));
        show(parse(null, DTD, "<r/>"));
        show(parse("<!ENTITY % defs \"<!ATTLIST r id ID #IMPLIED flag CDATA 'on'><!ENTITY hi 'yes'>\">%defs;",
                null, "<r id='abc'>&hi;</r>"));
        show(parse(null, "<!ENTITY % type 'CDATA'><!ENTITY % attrs \"label %type; 'from entity'\">"
                + "<!ATTLIST r %attrs;><!ENTITY % mode 'INCLUDE'><![ %mode; [<!ATTLIST r flag CDATA 'in'>]]>", "<r/>"));
        for (String bad : new String[]{"<![INCLUDE[", "<![IGNORE[ <![IGNORE[ ]]>",
                "<![OTHER[ ]]>", "<!ENTITY % loop '&#37;loop;'>%loop;"}) {
            try {
                parse(null,bad,"<r/>");
                System.out.println("accepted");
            } catch (SAXException expected) {
                System.out.println("invalid");
            }
        }
    }
}

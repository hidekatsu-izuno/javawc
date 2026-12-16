import java.io.StringReader;
import javax.xml.parsers.*;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.SchemaFactory;
import org.w3c.dom.*;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;

public class DomSchemaOverrideProbe {
    static final String XS = "http://www.w3.org/2001/XMLSchema";
    static final String XSD = "<xs:schema xmlns:xs='" + XS + "'>"
        + "<xs:complexType name='Base'><xs:attribute name='lang' type='xs:string' default='en'/></xs:complexType>"
        + "<xs:complexType name='Child'><xs:complexContent><xs:extension base='Base'>"
        + "<xs:attribute name='size' type='xs:int' use='required'/></xs:extension></xs:complexContent></xs:complexType>"
        + "<xs:complexType name='Other'/><xs:element name='base' type='Base'/>"
        + "<xs:element name='blocked' type='Base' block='extension'/>"
        + "<xs:element name='locked' type='xs:integer' block='restriction'/>"
        + "<xs:element name='num' type='xs:integer'/></xs:schema>";
    static void check(DocumentBuilder b, String name, String override, String attr, String text) throws Exception {
        String xml = "<" + name + " xmlns:x='" + XS + "' xmlns:i='http://www.w3.org/2001/XMLSchema-instance' i:type='"
            + override + "' " + attr + ">" + text + "</" + name + ">";
        try {
            Element root = b.parse(new InputSource(new StringReader(xml))).getDocumentElement();
            System.out.println(name + "/" + override + "/" + root.getSchemaTypeInfo().getTypeName()
                + "/" + root.getAttribute("lang") + "/" + root.getTextContent()
                + "/" + root.getAttribute("i:type") + "/" + root.hasAttribute("xmlns:xsi"));
        } catch (SAXException ex) {
            System.out.println(name + "/" + override + "/error");
        }
    }
    public static void main(String[] args) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setNamespaceAware(true);
        f.setSchema(SchemaFactory.newInstance(XS).newSchema(new StreamSource(new StringReader(XSD))));
        DocumentBuilder b = f.newDocumentBuilder();
        b.setErrorHandler(new DefaultHandler() {
            public void error(SAXParseException e) throws SAXException { throw e; }
        });
        check(b, "base", "Base", "", "");
        check(b, "base", "Child", "size='3'", "");
        check(b, "base", "Child", "", "");
        check(b, "base", "Child", "size='bad'", "");
        check(b, "base", "Other", "", "");
        check(b, "base", "Missing", "", "");
        check(b, "base", "bad:Child", "", "");
        check(b, "blocked", "Child", "size='3'", "");
        check(b, "locked", "x:int", "", " 3 ");
        check(b, "locked", "x:integer", "", " 3 ");
        check(b, "num", "x:int", "", " 3 ");
        check(b, "num", "x:byte", "", "300");
        check(b, "num", "x:string", "", "3");
        check(b, "num", "x:missing", "", "3");
    }
}

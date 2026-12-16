import java.io.StringReader;
import javax.xml.parsers.*;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.Element;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;

public class DomQNameEnumerationProbe extends DefaultHandler {
    static final String XS = "http://www.w3.org/2001/XMLSchema";
    static final String SCHEMA = "<xs:schema xmlns:xs='" + XS + "' xmlns:p='urn:code'>"
        + "<xs:simpleType name='Code'><xs:restriction base='xs:QName'>"
        + "<xs:enumeration value='p:A'/><xs:enumeration xmlns:p='urn:other' value='p:B'/>"
        + "<xs:enumeration value='local'/></xs:restriction></xs:simpleType>"
        + "<xs:simpleType name='Prefixed'><xs:restriction base='Code'>"
        + "<xs:pattern value='q:.*'/></xs:restriction></xs:simpleType>"
        + "<xs:element name='r'><xs:complexType><xs:sequence>"
        + "<xs:element name='a' type='Code'/><xs:element name='b' type='Prefixed'/>"
        + "<xs:element name='c'><xs:simpleType><xs:restriction base='xs:QName'>"
        + "<xs:enumeration value='p:C'/></xs:restriction></xs:simpleType></xs:element>"
        + "</xs:sequence><xs:attribute name='x'><xs:simpleType><xs:restriction base='xs:QName'>"
        + "<xs:enumeration value='p:X'/></xs:restriction></xs:simpleType></xs:attribute>"
        + "</xs:complexType></xs:element></xs:schema>";
    public void error(SAXParseException e) throws SAXException { throw e; }
    public static void main(String[] args) throws Exception {
        Schema schema = SchemaFactory.newInstance(XS).newSchema(new StreamSource(new StringReader(SCHEMA)));
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setNamespaceAware(true);
        factory.setSchema(schema);
        DocumentBuilder parser = factory.newDocumentBuilder();
        parser.setErrorHandler(new DomQNameEnumerationProbe());
        Validator validator = schema.newValidator();
        String xml = "<r xmlns:q='urn:code' xmlns:p='urn:other' x='q:X'>"
            + "<a>q:A</a><b>q:A</b><c>q:C</c></r>";
        for (String text : new String[]{xml, xml.replace("<a>q:A", "<a>p:B"),
                xml.replace("<a>q:A", "<a>p:A"), xml.replace("<a>q:A", "<a>local"),
                xml.replace("<a>q:A", "<a xmlns:q='urn:other'>q:B"),
                xml.replace("<b>q:A", "<b xmlns:d='urn:code'>d:A"),
                xml.replace("q:C", "p:C"), xml.replace("q:X", "p:X"),
                xml.replace("<a>q:A", "<a>q:B"), xml.replace("<a>q:A", "<a>missing:A")}) {
            try {
                Element root = parser.parse(new InputSource(new StringReader(text))).getDocumentElement();
                System.out.println(root.getAttribute("x") + " " + root.getTextContent());
            } catch (SAXException e) { System.out.println("DOM error"); }
            try {
                validator.validate(new StreamSource(new StringReader(text)));
                System.out.println("valid");
            } catch (SAXException e) { System.out.println("invalid"); }
        }
    }
}

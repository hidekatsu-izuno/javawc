import java.io.StringReader;
import javax.xml.parsers.*;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.*;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;

public class DomSchemaQNameProbe extends DefaultHandler {
    static final String XS = "http://www.w3.org/2001/XMLSchema";
    static final String XSD = "<xs:schema xmlns:xs='" + XS + "'>"
        + "<xs:simpleType name='Names'><xs:list itemType='xs:QName'/></xs:simpleType>"
        + "<xs:simpleType name='Code'><xs:restriction base='xs:QName'>"
        + "<xs:pattern value='xsi:.*'/></xs:restriction></xs:simpleType>"
        + "<xs:element name='r'><xs:complexType><xs:sequence>"
        + "<xs:element name='q' type='xs:QName'/><xs:element name='code' type='Code'/>"
        + "<xs:element name='list' type='Names'/></xs:sequence>"
        + "<xs:attribute name='name' type='xs:QName'/><xs:attribute name='label' type='xs:string'/>"
        + "</xs:complexType></xs:element></xs:schema>";
    public void error(SAXParseException e) throws SAXException { throw e; }
    public static void main(String[] args) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setNamespaceAware(true);
        f.setSchema(SchemaFactory.newInstance(XS).newSchema(new StreamSource(new StringReader(XSD))));
        DocumentBuilder b = f.newDocumentBuilder();
        b.setErrorHandler(new DomSchemaQNameProbe());
        String xml = "<r xmlns:xsi='urn:app' xmlns:i='http://www.w3.org/2001/XMLSchema-instance'"
            + " xmlns:javawcXsi='urn:busy' name='xsi:A' label='missing:string'>"
            + "<q xmlns:xsi='urn:inner' i:type='s:QName' xmlns:s='" + XS + "'>xsi:Q</q>"
            + "<code>xsi:C</code><list>xsi:L  javawcXsi:R xml:lang</list></r>";
        for (String v : new String[]{xml, xml.replace("xsi:A", "unbound:A"),
                xml.replace("xsi:Q", "unbound:Q"), xml.replace("xsi:L", "missing:L"),
                xml.replace("xsi:Q", "javawcXsi_:Q"), xml.replace("xsi:Q", "local"),
                xml.replace("xsi:C", "javawcXsi:C")}) {
            try {
                Element e = b.parse(new InputSource(new StringReader(v))).getDocumentElement();
                Element q = (Element)e.getFirstChild();
                System.out.println(e.getAttribute("name") + " " + e.getAttribute("label") + " "
                    + q.getTextContent() + " " + q.lookupNamespaceURI("xsi") + " " + e.getLastChild().getTextContent());
            } catch (SAXException ex) { System.out.println("error"); }
        }
    }
}

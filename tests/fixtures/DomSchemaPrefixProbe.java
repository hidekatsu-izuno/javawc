import java.io.StringReader;
import javax.xml.parsers.*;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.Element;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;

public class DomSchemaPrefixProbe {
    static final String XS = "http://www.w3.org/2001/XMLSchema";
    static final String XSD = "<xs:schema xmlns:xs='" + XS + "' targetNamespace='urn:app' xmlns:a='urn:app'>"
        + "<xs:complexType name='Base'/><xs:complexType name='Child'><xs:complexContent>"
        + "<xs:extension base='a:Base'><xs:attribute name='size' type='xs:int' use='required'/></xs:extension>"
        + "</xs:complexContent></xs:complexType><xs:element name='box' type='a:Base'/></xs:schema>";
    public static void main(String[] args) throws Exception {
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setNamespaceAware(true);
        f.setSchema(SchemaFactory.newInstance(XS).newSchema(new StreamSource(new StringReader(XSD))));
        DocumentBuilder b = f.newDocumentBuilder();
        b.setErrorHandler(new DefaultHandler() {
            public void error(SAXParseException e) throws SAXException { throw e; }
        });
        for (String attrs : new String[]{"i:type='xsi:Child' size='1'", "i:type='xsi:Child'", "i:type='xsi:Base'", "xsi:type='xsi:Base'"}) {
            String xml = "<xsi:box xmlns:xsi='urn:app' xmlns:javawcXsi='urn:reserved' "
                + "xmlns:i='http://www.w3.org/2001/XMLSchema-instance' " + attrs + "/>";
            try {
                Element e = b.parse(new InputSource(new StringReader(xml))).getDocumentElement();
                System.out.println(e.getTagName() + "/" + e.getSchemaTypeInfo().getTypeName() + "/"
                    + e.getAttribute("i:type") + "/" + e.lookupNamespaceURI("xsi") + "/" + e.lookupNamespaceURI("javawcXsi"));
            } catch (SAXException e) { System.out.println("error"); }
        }
    }
}

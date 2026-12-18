import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.TypeInfo;
import org.xml.sax.*;
import org.xml.sax.helpers.*;

public class XmlValidationNilProbe extends DefaultHandler {
    static final String XSI = XMLConstants.W3C_XML_SCHEMA_INSTANCE_NS_URI;
    static final String XSD = "<x:schema xmlns:x='" + XMLConstants.W3C_XML_SCHEMA_NS_URI + "'>"
        + "<x:element name='a' nillable='true' type='x:integer' default='12'/>"
        + "<x:element name='b' type='x:string'/>"
        + "<x:element name='c' nillable='true'><x:complexType><x:sequence>"
        + "<x:element name='child'/></x:sequence></x:complexType></x:element></x:schema>";
    TypeInfoProvider types;
    public void error(SAXParseException e) {
        System.out.println("error " + e.getLineNumber() + " " + e.getMessage());
    }
    public void startElement(String uri, String local, String name, Attributes a) {
        TypeInfo t = types.getAttributeTypeInfo(0);
        System.out.println("start " + name + " " + a.getValue(0) + " " + (t == null ? "-" : t.getTypeName()));
    }
    public void characters(char[] c, int off, int len) {
        System.out.println("text " + new String(c, off, len));
    }
    public void endElement(String uri, String local, String name) {
        System.out.println("end " + name);
    }
    public static void main(String[] args) throws Exception {
        ValidatorHandler h = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI)
            .newSchema(new StreamSource(new StringReader(XSD))).newValidatorHandler();
        XmlValidationNilProbe out = new XmlValidationNilProbe();
        out.types = h.getTypeInfoProvider();
        h.setContentHandler(out);
        h.setErrorHandler(out);
        for (String item : new String[]{"a true", "a 1", "a false", "a 0", "a true 9",
                "b true", "c true", "c 1", "a bad"}) {
            String[] parts = item.split(" ");
            String tag = parts[0];
            LocatorImpl loc = new LocatorImpl();
            h.setDocumentLocator(loc);
            h.startDocument();
            h.startPrefixMapping("i", XSI);
            AttributesImpl attrs = new AttributesImpl();
            attrs.addAttribute(XSI, "nil", "i:nil", "CDATA", parts[1]);
            loc.setLineNumber(4);
            h.startElement("", tag, tag, attrs);
            if (parts.length > 2) h.characters(parts[2].toCharArray(), 0, parts[2].length());
            loc.setLineNumber(7);
            h.endElement("", tag, tag);
            h.endPrefixMapping("i");
            h.endDocument();
        }
    }
}

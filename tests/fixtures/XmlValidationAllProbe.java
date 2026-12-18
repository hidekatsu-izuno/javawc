import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.xml.sax.*;
import org.xml.sax.helpers.*;

public class XmlValidationAllProbe extends DefaultHandler {
    public void error(SAXParseException ex) {
        System.out.println("error " + ex.getLineNumber() + " " + ex.getMessage());
    }
    public void startElement(String uri, String local, String name, Attributes attrs) {
        System.out.println("start " + name);
    }
    public void endElement(String uri, String local, String name) {
        System.out.println("end " + name);
    }
    public static void main(String[] args) throws Exception {
        SchemaFactory factory = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        XmlValidationAllProbe out = new XmlValidationAllProbe();
        for (int min : new int[]{1, 0}) {
            String schema = "<x:schema xmlns:x='" + XMLConstants.W3C_XML_SCHEMA_NS_URI + "'>"
                + "<x:element name='r'><x:complexType><x:all minOccurs='" + min + "'>"
                + "<x:element name='a'/><x:element name='b' minOccurs='0'/><x:element name='c'/>"
                + "</x:all></x:complexType></x:element></x:schema>";
            ValidatorHandler h = factory.newSchema(new StreamSource(new StringReader(schema))).newValidatorHandler();
            h.setContentHandler(out);
            h.setErrorHandler(out);
            for (String children : new String[]{"ca", "abc", "", "b", "a", "aa", "aba", "cbaa", "x"}) {
                System.out.println("min " + min + " children " + children);
                LocatorImpl at = new LocatorImpl();
                h.setDocumentLocator(at);
                h.startDocument();
                AttributesImpl attrs = new AttributesImpl();
                h.startElement("", "r", "r", attrs);
                for (int i = 0; i < children.length(); i++) {
                    at.setLineNumber(i + 1);
                    String name = children.substring(i, i + 1);
                    h.startElement("", name, name, attrs);
                    h.endElement("", name, name);
                }
                at.setLineNumber(20);
                h.endElement("", "r", "r");
                h.endDocument();
            }
        }
    }
}

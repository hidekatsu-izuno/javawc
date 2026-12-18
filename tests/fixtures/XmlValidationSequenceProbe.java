import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.SchemaFactory;
import javax.xml.validation.ValidatorHandler;
import org.xml.sax.SAXParseException;
import org.xml.sax.helpers.AttributesImpl;
import org.xml.sax.helpers.DefaultHandler;
import org.xml.sax.helpers.LocatorImpl;

public class XmlValidationSequenceProbe extends DefaultHandler {
    private static final String XSD = "<x:schema xmlns:x='" + XMLConstants.W3C_XML_SCHEMA_NS_URI + "'>"
        + "<x:complexType name='group'><x:sequence>"
        + "<x:element name='a' type='x:string'/>"
        + "<x:element name='b' type='x:string' minOccurs='0' maxOccurs='2'/>"
        + "</x:sequence></x:complexType>"
        + "<x:complexType name='base'><x:sequence>"
        + "<x:element name='a' type='x:string'/>"
        + "</x:sequence></x:complexType>"
        + "<x:element name='d'><x:complexType><x:complexContent>"
        + "<x:extension base='base'><x:sequence><x:element name='b' type='x:string'/>"
        + "</x:sequence></x:extension></x:complexContent></x:complexType></x:element>"
        + "<x:element name='r'><x:complexType><x:sequence>"
        + "<x:element name='g' type='group' maxOccurs='unbounded'/>"
        + "<x:element name='z' type='x:string'/>"
        + "</x:sequence></x:complexType></x:element></x:schema>";

    public void error(SAXParseException ex) {
        System.out.println("error " + ex.getLineNumber() + " " + ex.getMessage());
    }
    public void startElement(String uri, String local, String name, org.xml.sax.Attributes attrs) {
        System.out.println("start " + name);
    }
    public void endElement(String uri, String local, String name) {
        System.out.println("end " + name);
    }

    public static void main(String[] args) throws Exception {
        ValidatorHandler h = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI)
            .newSchema(new StreamSource(new StringReader(XSD))).newValidatorHandler();
        XmlValidationSequenceProbe output = new XmlValidationSequenceProbe();
        h.setContentHandler(output);
        h.setErrorHandler(output);
        for (String sequence : new String[] {"rgaAbBbBGgaAGzZR",
                "rgGzZR", "rgbBGzZR", "rgaAaAGzZR", "rgaAbBbBbBGzZR",
                "rgaAGR", "rR", "rgaAGzZzZR", "wW", "daAbBD", "dbBD", "daAD", "dD", "daAbBbBD"}) {
            System.out.println(sequence);
            LocatorImpl at = new LocatorImpl();
            h.setDocumentLocator(at);
            h.startDocument();
            for (int i = 0; i < sequence.length(); i++) {
                at.setLineNumber(i + 1);
                String token = sequence.substring(i, i + 1);
                if (token.equals(token.toLowerCase())) {
                    h.startElement("", token, token, new AttributesImpl());
                } else {
                    h.endElement("", token.toLowerCase(), token.toLowerCase());
                }
            }
            h.endDocument();
        }
    }
}

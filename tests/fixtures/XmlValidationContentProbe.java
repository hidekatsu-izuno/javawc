import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.SchemaFactory;
import javax.xml.validation.ValidatorHandler;
import org.xml.sax.Attributes;
import org.xml.sax.SAXParseException;
import org.xml.sax.helpers.AttributesImpl;
import org.xml.sax.helpers.DefaultHandler;
import org.xml.sax.helpers.LocatorImpl;

public class XmlValidationContentProbe extends DefaultHandler {
    private static final String XSD = "<x:schema xmlns:x='" + XMLConstants.W3C_XML_SCHEMA_NS_URI + "'>"
        + "<x:element name='r'><x:complexType><x:sequence>"
        + "<x:choice maxOccurs='unbounded'>"
        + "<x:element name='e'><x:complexType/></x:element>"
        + "<x:element name='s' type='x:string'/>"
        + "<x:element name='v'><x:complexType><x:simpleContent><x:extension base='x:string'/>"
        + "</x:simpleContent></x:complexType></x:element>"
        + "<x:element name='m'><x:complexType mixed='true'/></x:element>"
        + "<x:element name='o'><x:complexType><x:sequence>"
        + "<x:element name='a' minOccurs='0'/></x:sequence></x:complexType></x:element>"
        + "</x:choice></x:sequence></x:complexType></x:element></x:schema>";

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
        ValidatorHandler h = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI)
            .newSchema(new StreamSource(new StringReader(XSD))).newValidatorHandler();
        XmlValidationContentProbe output = new XmlValidationContentProbe();
        h.setContentHandler(output);
        h.setErrorHandler(output);
        for (String name : new String[]{"e","s","v","m","o"}) {
            LocatorImpl at = new LocatorImpl();
            h.setDocumentLocator(at);
            h.startDocument();
            h.startElement("", "r", "r", new AttributesImpl());
            for (int i=0; i<5; ++i) {
                at.setLineNumber(i*10+1);
                h.startElement("", name, name, new AttributesImpl());
                at.setLineNumber(i*10+2);
                if (i==1 || i==2 || i==4) h.characters(new char[]{i==1 ? ' ' : 't'},0,1);
                if (i>=3) {
                    h.startElement("", "a", "a", new AttributesImpl());
                    h.endElement("", "a", "a");
                }
                at.setLineNumber(i*10+3);
                h.endElement("", name, name);
            }
            h.endElement("", "r", "r");
            h.endDocument();
        }
    }
}

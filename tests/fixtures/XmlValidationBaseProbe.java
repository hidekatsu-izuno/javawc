import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.SchemaFactory;
import org.xml.sax.SAXException;

public class XmlValidationBaseProbe {
    private static void check(String name, String parent, String extra) throws Exception {
        String schema = "<x:schema xmlns:x='" + XMLConstants.W3C_XML_SCHEMA_NS_URI + "'>"
            + "<x:complexType name='child'><x:complexContent><x:extension base='" + parent + "'/>"
            + "</x:complexContent></x:complexType>" + extra
            + "<x:element name='r' type='child'/></x:schema>";
        try {
            SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI)
                .newSchema(new StreamSource(new StringReader(schema))).newValidatorHandler();
            System.out.println(name + " accepted");
        } catch (SAXException ex) {
            System.out.println(name + " rejected");
        }
    }
    public static void main(String[] args) throws Exception {
        check("missing", "absent", "");
        check("forward", "base", "<x:complexType name='base'/>");
        check("builtin", "x:anyType", "");
        check("simple", "x:string", "");
        check("recursive", "child", "");
    }
}

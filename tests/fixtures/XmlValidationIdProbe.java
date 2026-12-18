import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.transform.dom.DOMResult;
import javax.xml.transform.dom.DOMSource;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.Schema;
import javax.xml.validation.SchemaFactory;
import org.w3c.dom.DOMException;
import org.w3c.dom.Document;
import org.w3c.dom.Element;
import org.xml.sax.InputSource;

public class XmlValidationIdProbe {
    public static void main(String[] args) throws Exception {
        String xsd = "<xs:schema xmlns:xs='http://www.w3.org/2001/XMLSchema'>"
                + "<xs:element name='entry'><xs:complexType>"
                + "<xs:attribute name='key' type='xs:ID'/>"
                + "</xs:complexType></xs:element></xs:schema>";
        Schema schema = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI)
                .newSchema(new StreamSource(new StringReader(xsd)));
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setNamespaceAware(true);
        DocumentBuilder builder = factory.newDocumentBuilder();
        for (String mode : new String[]{"check", "new", "target", "same"}) {
            Document input = builder.parse(new InputSource(new StringReader("<entry key='a'/>")));
            DOMResult output = "check".equals(mode) ? null : "new".equals(mode) ? new DOMResult()
                    : new DOMResult("same".equals(mode) ? input : builder.newDocument());
            try {
                schema.newValidator().validate(new DOMSource(input), output);
                Document doc = output == null ? input : (Document) output.getNode();
                Element root = doc.getDocumentElement();
                System.out.println(mode + " " + root.getAttributeNode("key").isId()
                        + " " + (doc.getElementById("a") == root));
            } catch (DOMException ex) {
                System.out.println(mode + " DOMException " + ex.code);
            }
        }
    }
}

import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilder;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.transform.dom.DOMResult;
import javax.xml.transform.dom.DOMSource;
import javax.xml.transform.stream.StreamResult;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.SchemaFactory;
import javax.xml.validation.Validator;
import org.w3c.dom.Document;
import org.w3c.dom.Element;
import org.xml.sax.InputSource;
import org.xml.sax.SAXParseException;

public class XmlValidationDomProbe {
    static final String XSD = "<xs:schema xmlns:xs='http://www.w3.org/2001/XMLSchema'>"
            + "<xs:complexType name='Order'><xs:sequence>"
            + "<xs:element name='count' type='xs:integer' default='5'/></xs:sequence>"
            + "<xs:attribute name='id' type='xs:string' use='required'/>"
            + "<xs:attribute name='unit' type='xs:string' default='kg'/>"
            + "</xs:complexType><xs:element name='order' type='Order'/></xs:schema>";

    static void inspect(Document doc) {
        Element order = doc.getDocumentElement();
        org.w3c.dom.TypeInfo info = order.getSchemaTypeInfo();
        String typeName = info.getTypeName();
        System.out.println(order.getTagName() + "/" + order.getTextContent() + "/"
                + order.getAttribute("unit") + "/" + (doc.getElementById("a") == order)
                + "/" + typeName);
    }

    public static void main(String[] args) throws Exception {
        Validator validator = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI)
                .newSchema(new StreamSource(new StringReader(XSD))).newValidator();
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setNamespaceAware(true);
        DocumentBuilder builder = factory.newDocumentBuilder();
        Document doc = builder.parse(new InputSource(new StringReader("<order id='a'><count/></order>")));
        DOMSource source = new DOMSource(doc);
        validator.validate(source);
        inspect(doc);
        DOMResult result = new DOMResult();
        validator.validate(source, result);
        inspect((Document) result.getNode());
        inspect(doc);
        Document target = builder.newDocument();
        validator.validate(new DOMSource(doc.getDocumentElement()), new DOMResult(target));
        inspect(target);
        try {
            validator.validate(source, new StreamResult());
        } catch (IllegalArgumentException expected) {
            System.out.println("wrong result");
        }
        validator.validate(source, new DOMResult(doc));
        inspect(doc);
        doc.getDocumentElement().getFirstChild().setTextContent("bad");
        try {
            validator.validate(source);
        } catch (SAXParseException expected) {
            System.out.println("bad count");
        }
        Document nested = builder.parse(new InputSource(new StringReader(
                "<parent><order id='a'><count/></order><other/></parent>")));
        Element order = (Element) nested.getDocumentElement().getFirstChild();
        validator.validate(new DOMSource(order), new DOMResult(order));
        System.out.println(order.getAttribute("unit") + "/" + order.getTextContent());
        DOMResult empty = new DOMResult();
        validator.validate(new DOMSource(), empty);
        System.out.println(empty.getNode() == null);
    }
}

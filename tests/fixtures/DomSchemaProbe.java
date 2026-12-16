import java.io.StringReader;
import javax.xml.parsers.*;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.w3c.dom.*;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;

public class DomSchemaProbe {
    static final String XSD = "<xs:schema xmlns:xs='http://www.w3.org/2001/XMLSchema'>"
        + "<xs:complexType name='Book'><xs:sequence>"
        + "<xs:element name='count' type='xs:integer' default='5'/>"
        + "</xs:sequence><xs:attribute name='id' type='xs:ID' use='required'/>"
        + "<xs:attribute name='lang' type='xs:string' default='en'/>"
        + "<xs:attribute name='edition' type='xs:integer' fixed='2'/>"
        + "</xs:complexType><xs:element name='book' type='Book'/></xs:schema>";
    static void type(TypeInfo info) {
        System.out.println(info.getTypeName() + "/" + info.getTypeNamespace());
    }
    static Document parse(DocumentBuilder b, String xml) throws Exception {
        return b.parse(new InputSource(new StringReader(xml)));
    }
    public static void main(String[] args) throws Exception {
        Schema schema = SchemaFactory.newInstance("http://www.w3.org/2001/XMLSchema")
            .newSchema(new StreamSource(new StringReader(XSD)));
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setNamespaceAware(true);
        System.out.println(f.getSchema() == null);
        f.setSchema(schema);
        System.out.println(f.getSchema() == schema);
        DocumentBuilder b = f.newDocumentBuilder();
        f.setSchema(null);
        b.reset();
        System.out.println((b.getSchema() == schema) + "/" + (f.newDocumentBuilder().getSchema() == null));
        b.setErrorHandler(new DefaultHandler() {
            public void error(SAXParseException e) throws SAXException {
                throw new SAXException("invalid");
            }
        });
        Document d = parse(b, "<book id='b'><count/></book>");
        Element book = d.getDocumentElement();
        type(book.getSchemaTypeInfo());
        System.out.println(d.getElementById("b") == book);
        for (String name : new String[]{"id", "lang", "edition"}) {
            Attr attr = book.getAttributeNode(name);
            System.out.println(attr.getValue() + "/" + attr.getSpecified() + "/" + attr.isId());
            type(attr.getSchemaTypeInfo());
        }
        Element count = (Element)book.getFirstChild();
        type(count.getSchemaTypeInfo());
        System.out.println(count.getTextContent());
        try { parse(b, "<book><count>3</count></book>"); }
        catch (SAXException e) { System.out.println(e.getMessage()); }
        System.out.println(parse(b, "<book id='a' lang='fr'><count>4</count></book>")
                .getDocumentElement().getAttributeNode("lang").getSpecified());
        String namespaced = "<xs:schema xmlns:xs='http://www.w3.org/2001/XMLSchema'"
            + " targetNamespace='urn:books' xmlns:b='urn:books' elementFormDefault='qualified'>"
            + "<xs:complexType name='Shelf'><xs:sequence><xs:element name='name' type='xs:string'/>"
            + "</xs:sequence><xs:attribute name='open' type='xs:boolean' default='true'/>"
            + "</xs:complexType><xs:element name='shelf' type='b:Shelf'/></xs:schema>";
        f.setSchema(SchemaFactory.newInstance("http://www.w3.org/2001/XMLSchema")
            .newSchema(new StreamSource(new StringReader(namespaced))));
        Element shelf = parse(f.newDocumentBuilder(),
            "<s:shelf xmlns:s='urn:books'><s:name>Books</s:name></s:shelf>").getDocumentElement();
        type(shelf.getSchemaTypeInfo());
        type(((Element)shelf.getFirstChild()).getSchemaTypeInfo());
        System.out.println(shelf.getAttribute("open"));
    }
}

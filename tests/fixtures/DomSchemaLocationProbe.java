import java.io.StringReader;
import javax.xml.parsers.*;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;

public class DomSchemaLocationProbe {
    static final String XS = "http://www.w3.org/2001/XMLSchema";
    static final String XSD = "<xs:schema xmlns:xs='" + XS + "'>"
        + "<xs:element name='items'><xs:complexType><xs:sequence>"
        + "<xs:element name='item' maxOccurs='unbounded'><xs:complexType>"
        + "<xs:attribute name='code' type='xs:string' use='required'/>"
        + "</xs:complexType></xs:element></xs:sequence></xs:complexType></xs:element>"
        + "</xs:schema>";
    static final String URI = "https://example.invalid/path/items.xml";
    static final String XML = "<?xml version='1.0'?>\r\n<items>\n  <item />\n"
        + "  <!--日本語--><item></item><item code='ok'/>\n\t<item\n   />\n</items>";
    static class Handler extends DefaultHandler {
        public void error(SAXParseException e) {
            System.out.println(e.getPublicId() + "/" + e.getSystemId() + "/" + e.getLineNumber() + "/" + e.getColumnNumber());
        }
    }
    public static void main(String[] args) throws Exception {
        Schema s = SchemaFactory.newInstance(XS).newSchema(new StreamSource(new StringReader(XSD)));
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setNamespaceAware(true);
        f.setIgnoringComments(true);
        f.setSchema(s);
        DocumentBuilder b = f.newDocumentBuilder();
        b.setErrorHandler(new Handler());
        InputSource in = new InputSource(new StringReader(XML));
        in.setSystemId(URI);
        in.setPublicId("public-doc");
        b.parse(in);
        Validator v = s.newValidator();
        v.setErrorHandler(new Handler());
        StreamSource src = new StreamSource(new StringReader(XML));
        src.setPublicId("public-doc");
        src.setSystemId(URI);
        v.validate(src);
        b.parse(new java.io.ByteArrayInputStream("<items><item/></items>".getBytes("UTF-8")), URI);
        b.parse(new java.io.ByteArrayInputStream("<items><item/></items>".getBytes("UTF-8")));
    }
}

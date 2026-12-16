import java.io.StringReader;
import javax.xml.parsers.*;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;

public class DomSchemaEndProbe {
    static final String XS = "http://www.w3.org/2001/XMLSchema";
    static final String XSD = "<xs:schema xmlns:xs='" + XS + "'>"
        + "<xs:element name='row'><xs:complexType><xs:sequence>"
        + "<xs:element name='value' type='xs:int' maxOccurs='unbounded'/>"
        + "<xs:element name='last' type='xs:string'/>"
        + "</xs:sequence><xs:attribute name='key' use='required' type='xs:string'/>"
        + "</xs:complexType></xs:element><xs:element name='num' type='xs:integer'/>"
        + "<xs:element name='color'><xs:simpleType><xs:restriction base='xs:string'>"
        + "<xs:enumeration value='red'/></xs:restriction></xs:simpleType></xs:element></xs:schema>";
    static class Handler extends DefaultHandler {
        public void error(SAXParseException e) {
            System.out.print(" " + e.getLineNumber() + "/" + e.getColumnNumber());
        }
    }
    public static void main(String[] args) throws Exception {
        Schema s = SchemaFactory.newInstance(XS).newSchema(new StreamSource(new StringReader(XSD)));
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setNamespaceAware(true);
        f.setIgnoringComments(true);
        f.setSchema(s);
        DocumentBuilder b = f.newDocumentBuilder();
        Validator v = s.newValidator();
        b.setErrorHandler(new Handler());
        v.setErrorHandler(new Handler());
        for (String xml : new String[]{
                "<color>blue</color>",
                "<num>abc</num>",
                "<num>\r\n  bad\n</num>",
                "<num/>",
                "<num></num>",
                "<!--🌳--><row><value>1</value><last/></row>",
                "<row key='a'><value>12</value>\n</row>",
                "<row key='a'>\n<value>x</value><value>y</value>\n</row>",
                "<row key='a'><value><![CDATA[🧭]]></value><!-- </row> --><last/></row>",
                "<row key='🌳 > x'><value>bad</value><last/></row>"}) {
            System.out.print("DOM");
            b.parse(new InputSource(new StringReader(xml)));
            System.out.print(" Validator");
            v.validate(new StreamSource(new StringReader(xml)));
            System.out.println();
        }
    }
}

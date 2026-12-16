import java.io.ByteArrayInputStream;
import java.io.StringReader;
import javax.xml.parsers.*;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;

public class DomSchemaEncodingProbe {
    static final String XS = "http://www.w3.org/2001/XMLSchema";
    static final String XSD = "<xs:schema xmlns:xs='" + XS + "'>"
        + "<xs:element name='num' type='xs:int'/>"
        + "<xs:element name='node'><xs:complexType><xs:sequence>"
        + "<xs:element ref='node' minOccurs='0'/>"
        + "<xs:element name='tail' type='xs:string'/>"
        + "</xs:sequence></xs:complexType></xs:element></xs:schema>";
    static class Handler extends DefaultHandler {
        public void error(SAXParseException e) {
            System.out.print(" " + e.getLineNumber() + "/" + e.getColumnNumber());
        }
    }
    public static void main(String[] args) throws Exception {
        Schema s = SchemaFactory.newInstance(XS).newSchema(new StreamSource(new StringReader(XSD)));
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setNamespaceAware(true);
        f.setSchema(s);
        DocumentBuilder b = f.newDocumentBuilder();
        Validator v = s.newValidator();
        b.setErrorHandler(new Handler());
        v.setErrorHandler(new Handler());
        for (String enc : new String[]{"UTF-8","UTF-16","UTF-16BE","UTF-16LE","ISO-8859-1"}) {
            String header = "<?xml version='1.0' encoding='" + enc + "'?>\r\n";
            String sample = enc.equals("ISO-8859-1") ? "café" : "🌳雪";
            byte[] good = (header + "<node><tail>" + sample + "</tail></node>").getBytes(enc);
            org.w3c.dom.Document doc = b.parse(new ByteArrayInputStream(good));
            System.out.println(doc.getInputEncoding() + "/" + doc.getXmlEncoding() + "/"
                    + doc.getDocumentElement().getTextContent());
            v.validate(new StreamSource(new ByteArrayInputStream(good)));
            b.setEntityResolver(new DefaultHandler());
            org.w3c.dom.Document resolved = b.parse(new ByteArrayInputStream(good));
            System.out.println(resolved.getInputEncoding() + "/" + resolved.getXmlEncoding() + "/"
                    + resolved.getDocumentElement().getTextContent());
            b.setEntityResolver(null);
            for (String body : new String[]{"<num>café</num>", "<num>\r\n<!--é-->bad</num>",
                    "<node>\n  <node/>\n</node>",
                    "<node><node><node/>\n</node>\n</node>",
                    "<node><node><tail/></node>\n</node>"}) {
                String xml = header + body;
                byte[] bytes = xml.getBytes(enc);
                System.out.print(enc + " DOM");
                b.parse(new ByteArrayInputStream(bytes));
                System.out.print(" Validator");
                v.validate(new StreamSource(new ByteArrayInputStream(bytes)));
                System.out.println();
            }
        }
    }
}

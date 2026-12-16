import java.io.StringReader;
import javax.xml.parsers.*;
import javax.xml.transform.stream.*;
import javax.xml.validation.*;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;

public class DomEntityLocationProbe extends DefaultHandler {
    static final String XS = "http://www.w3.org/2001/XMLSchema";
    static final String XSD = "<xs:schema xmlns:xs='" + XS + "'>"
        + "<xs:element name='r'><xs:complexType><xs:sequence>"
        + "<xs:element name='n' maxOccurs='unbounded'><xs:complexType><xs:simpleContent>"
        + "<xs:extension base='xs:integer'><xs:attribute name='id' use='required'/></xs:extension>"
        + "</xs:simpleContent></xs:complexType></xs:element></xs:sequence></xs:complexType></xs:element></xs:schema>";
    static final String DTD = "<!DOCTYPE r [<!ENTITY n '<n>x</n>'><!ENTITY a '&n;<n>y</n>'>"
        + "<!ENTITY ext SYSTEM 'data.xml'>]>";
    static final String URI = "file:/main.xml";
    public InputSource resolveEntity(String pub, String sys) {
        InputSource in = xml("<?xml encoding='UTF-8'?><n>z</n>\r\n &n;<n>bad</n>");
        in.setPublicId("part");
        in.setSystemId("file:/part.xml");
        return in;
    }
    static InputSource xml(String text) { return new InputSource(new StringReader(text)); }
    public void error(SAXParseException e) {
        System.out.println(e.getPublicId() + " " + e.getSystemId() + " " + e.getLineNumber() + ":" + e.getColumnNumber());
    }
    public static void main(String[] args) throws Exception {
        Schema schema = SchemaFactory.newInstance(XS).newSchema(new StreamSource(new StringReader(XSD)));
        DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
        f.setNamespaceAware(true);
        f.setSchema(schema);
        DomEntityLocationProbe h = new DomEntityLocationProbe();
        for (boolean external : new boolean[]{false,true}) {
            DocumentBuilder builder = f.newDocumentBuilder();
            builder.setErrorHandler(h);
            if (external) builder.setEntityResolver(h);
            String data = DTD + "<r><n>v</n>&a;" + (external ? "&ext;" : "") + "<n>w</n></r>";
            InputSource input = xml(data);
            input.setPublicId("main");
            input.setSystemId(URI);
            System.out.println("builder " + external);
            builder.parse(input);
            if (!external) {
                Validator v = schema.newValidator();
                v.setErrorHandler(h);
                System.out.println("validator");
                v.validate(new StreamSource(new StringReader(data), URI));
            }
        }
    }
}

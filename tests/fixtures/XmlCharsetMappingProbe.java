import java.io.*;
import javax.xml.parsers.*;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.xml.sax.*;
import org.xml.sax.helpers.DefaultHandler;
import org.w3c.dom.Document;

public class XmlCharsetMappingProbe {
    static class Handler extends DefaultHandler {
        final StringBuilder text = new StringBuilder();
        public void characters(char[] ch, int start, int length) {
            text.append(ch, start, length);
        }
    }
    static void check(String name, String value) throws Exception {
        String head = "<?xml version='1.0' encoding='" + name + "'?>";
        String text = head + "<v a='" + value + "'>" + value + "</v>";
        byte[] raw = text.getBytes(name);
        DocumentBuilder db = DocumentBuilderFactory.newInstance().newDocumentBuilder();
        Document doc = db.parse(new ByteArrayInputStream(raw));
        System.out.println(name + " " + doc.getInputEncoding() + " " + doc.getXmlEncoding() + " "
                + doc.getDocumentElement().getAttribute("a").hashCode() + " "
                + doc.getDocumentElement().getTextContent().hashCode());
        System.out.println(db.parse(new InputSource(new StringReader(text)))
                .getDocumentElement().getTextContent().hashCode());
        Handler h = new Handler();
        SAXParserFactory.newInstance().newSAXParser().parse(new ByteArrayInputStream(raw), h);
        System.out.println(h.text.toString().hashCode());
        String xs = "http://www.w3.org/2001/XMLSchema";
        String xsd = head + "<xs:schema xmlns:xs='" + xs + "'><xs:element name='v'>"
                + "<xs:simpleType><xs:restriction base='xs:string'><xs:enumeration value='"
                + value + "'/></xs:restriction></xs:simpleType></xs:element></xs:schema>";
        for (boolean reader : new boolean[]{false, true}) {
            StreamSource source = reader ? new StreamSource(new StringReader(xsd))
                    : new StreamSource(new ByteArrayInputStream(xsd.getBytes(name)));
            try {
                Validator v = SchemaFactory.newInstance(xs).newSchema(source).newValidator();
                String instance = "<v>" + value + "</v>";
                v.validate(new StreamSource(new StringReader(instance)));
                v.validate(new StreamSource(new ByteArrayInputStream((head + instance).getBytes(name))));
                System.out.println("valid " + reader);
            } catch (SAXException error) {
                System.out.println(error.getClass().getName());
            }
        }
    }
    public static void main(String[] args) throws Exception {
        check("Shift_JIS", "\u301c");
        check("windows-31j", "\uff5e");
        check("EUC-JP", "\u301c");
        check("Big5", "\u2022");
        check("ISO-8859-1", "\u0080");
        check("UTF-16", "\u96ea");
    }
}

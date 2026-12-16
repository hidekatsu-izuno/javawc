import java.io.*;
import javax.xml.XMLConstants;
import javax.xml.transform.sax.SAXSource;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;
import org.xml.sax.*;
import org.xml.sax.helpers.*;

public class XmlValidationLocationProbe extends XMLFilterImpl {
    static final String XSD = "<s:schema xmlns:s='http://www.w3.org/2001/XMLSchema'>"
        + "<s:element name='root'><s:complexType><s:sequence>"
        + "<s:element name='n' type='s:integer' maxOccurs='unbounded'/>"
        + "</s:sequence></s:complexType></s:element></s:schema>";
    final LocatorImpl at = new LocatorImpl();
    final boolean located;
    XmlValidationLocationProbe(boolean located) { this.located = located; }
    void mark(int line) {
        at.setPublicId("public" + line);
        at.setSystemId("file:/source" + line + ".xml");
        at.setLineNumber(line);
        at.setColumnNumber(100 + line);
    }
    public void parse(InputSource input) throws SAXException {
        mark(1);
        if (located) setDocumentLocator(at);
        startDocument();
        mark(2);
        startElement("", "root", "root", new AttributesImpl());
        for (int n = 1; n <= 2; n++) {
            mark(n * 10);
            AttributesImpl a = new AttributesImpl();
            if (n == 1) a.addAttribute("", "bad", "bad", "CDATA", "1");
            startElement("", "n", "n", a);
            characters("bad".toCharArray(), 0, 3);
            mark(n * 10 + 1);
            endElement("", "n", "n");
        }
        mark(30);
        endElement("", "root", "root");
        mark(31);
        endDocument();
    }
    static class Errors extends DefaultHandler {
        public void error(SAXParseException e) {
            System.out.println(e.getPublicId() + "/" + e.getSystemId() + "/"
                + e.getLineNumber() + "/" + e.getColumnNumber());
        }
    }
    public static void main(String[] args) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        Validator v = f.newSchema(new StreamSource(new StringReader(XSD))).newValidator();
        v.setErrorHandler(new Errors());
        for (boolean located : new boolean[]{true,false}) {
            InputSource input = new InputSource("file:/input.xml");
            input.setPublicId("input");
            v.validate(new SAXSource(new XmlValidationLocationProbe(located),input));
        }
    }
}

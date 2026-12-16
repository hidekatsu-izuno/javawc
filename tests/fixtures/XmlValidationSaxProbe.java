import java.io.ByteArrayInputStream;
import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.parsers.DocumentBuilderFactory;
import javax.xml.transform.Source;
import javax.xml.transform.dom.DOMSource;
import javax.xml.transform.sax.SAXResult;
import javax.xml.transform.sax.SAXSource;
import javax.xml.transform.stream.StreamResult;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.SchemaFactory;
import javax.xml.validation.Validator;
import org.xml.sax.Attributes;
import org.xml.sax.InputSource;
import org.xml.sax.SAXParseException;
import org.xml.sax.helpers.DefaultHandler;

public class XmlValidationSaxProbe {
    static final String XSD = "<xs:schema xmlns:xs='http://www.w3.org/2001/XMLSchema' targetNamespace='urn:test'>"
            + "<xs:element name='order'><xs:complexType><xs:sequence>"
            + "<xs:element name='count' type='xs:integer' default='5'/>"
            + "</xs:sequence><xs:attribute name='unit' type='xs:string' default='kg'/>"
            + "</xs:complexType></xs:element></xs:schema>";
    static final String XML = "<t:order xmlns:t='urn:test'><count/></t:order>";

    static SAXSource source(String xml) {
        return new SAXSource(new InputSource(new StringReader(xml)));
    }

    static class Sink extends DefaultHandler {
        StringBuilder out = new StringBuilder();
        public void startDocument() { out.append("["); }
        public void endDocument() { out.append("]"); }
        public void startPrefixMapping(String prefix, String uri) { out.append(prefix).append('=').append(uri); }
        public void endPrefixMapping(String prefix) { out.append('/').append(prefix); }
        public void startElement(String uri, String local, String q, Attributes attrs) {
            out.append('+').append(q).append('/').append(uri).append('/').append(local);
            if (attrs.getLength() > 0) out.append('=').append(attrs.getValue("unit"));
        }
        public void characters(char[] chars, int start, int length) { out.append(chars, start, length); }
        public void endElement(String uri, String local, String q) { out.append('-').append(q); }
    }

    public static void main(String[] args) throws Exception {
        SchemaFactory sf = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        Validator validator = sf.newSchema(new StreamSource(new StringReader(XSD))).newValidator();
        Sink sink = new Sink();
        validator.validate(source(XML), new SAXResult(sink));
        System.out.println(sink.out.toString());
        sink.out.setLength(0);
        String literal = XML.replace("<t:order ", "<t:order unit='個' ");
        InputSource bytes = new InputSource(new ByteArrayInputStream(literal.getBytes("Shift_JIS")));
        bytes.setEncoding("Shift_JIS");
        validator.validate(new SAXSource(bytes), new SAXResult(sink));
        System.out.println(sink.out.toString());
        validator.validate(source(XML), new SAXResult());
        validator.validate(source(XML));
        try {
            validator.validate(source(XML.replace("<count/>", "<count>bad</count>")));
        } catch (SAXParseException expected) {
            System.out.println("invalid count");
        }
        try {
            validator.validate(source(XML), new StreamResult());
        } catch (IllegalArgumentException expected) {
            System.out.println("incompatible result");
        }
        DocumentBuilderFactory df = DocumentBuilderFactory.newInstance();
        df.setNamespaceAware(true);
        DOMSource schema = new DOMSource(df.newDocumentBuilder().parse(new InputSource(new StringReader(XSD))));
        for (Source input : new Source[] {source(XSD), schema}) {
            sf.newSchema(input).newValidator().validate(source(XML));
            System.out.println("schema ok");
        }
        String second = XSD.replace("urn:test", "urn:other");
        sf.newSchema(new Source[] {schema, source(second)}).newValidator()
            .validate(source(XML.replace("urn:test", "urn:other")));
        System.out.println("both ok");
    }
}

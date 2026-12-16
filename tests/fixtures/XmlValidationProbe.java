import java.io.ByteArrayInputStream;
import java.io.StringReader;
import java.io.StringWriter;
import java.io.ByteArrayOutputStream;
import javax.xml.transform.stream.StreamResult;
import javax.xml.transform.dom.DOMResult;
import javax.xml.XMLConstants;
import javax.xml.transform.Source;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.Schema;
import javax.xml.validation.SchemaFactory;
import javax.xml.validation.Validator;
import org.xml.sax.SAXParseException;
import org.xml.sax.helpers.DefaultHandler;

public class XmlValidationProbe {
    static final String XSD =
            "<xs:schema xmlns:xs='http://www.w3.org/2001/XMLSchema'>" +
            "<xs:element name='count' type='xs:integer'/>" +
            "<xs:element name='color'><xs:simpleType><xs:restriction base='xs:string'>" +
            "<xs:enumeration value='green'/><xs:enumeration value='red'/>" +
            "</xs:restriction></xs:simpleType></xs:element></xs:schema>";

    static StreamSource source(String xml) {
        return new StreamSource(new StringReader(xml));
    }

    static StreamSource bytes(String xml) throws Exception {
        return new StreamSource(new ByteArrayInputStream(xml.getBytes("UTF-8")));
    }

    static final class Handler extends DefaultHandler {
        int errors;
        @Override public void error(SAXParseException exception) { errors++; }
    }

    static void check(Validator validator, String xml) throws Exception {
        try {
            validator.validate(source(xml));
            System.out.println("valid");
        } catch (SAXParseException expected) {
            System.out.println("invalid");
        }
    }

    static void output(SchemaFactory factory) throws Exception {
        String schema = "<xs:schema xmlns:xs='http://www.w3.org/2001/XMLSchema'>"
                + "<xs:element name='item'><xs:complexType mixed='true'>"
                + "<xs:attribute name='unit' type='xs:string' default='kg'/>"
                + "</xs:complexType></xs:element></xs:schema>";
        Validator validator = factory.newSchema(source(schema)).newValidator();
        StringWriter text = new StringWriter();
        validator.validate(bytes("<item>あ&amp;é</item>"), new StreamResult(text));
        System.out.println(text.toString());
        ByteArrayOutputStream data = new ByteArrayOutputStream();
        validator.validate(source("<item unit='個'>1</item>"), new StreamResult(data));
        System.out.println(data.toString("UTF-8"));
        StringWriter nested = new StringWriter();
        String namespaced = schema.replace("<xs:schema ", "<xs:schema targetNamespace='urn:test' ");
        factory.newSchema(source(namespaced)).newValidator().validate(
                source("<?test value?><t:item xmlns:t='urn:test' unit='g'><!--ignored--><![CDATA[A & B]]></t:item>"),
                new StreamResult(nested));
        System.out.println(nested.toString());
        try {
            validator.validate(source("<other/>"), new StreamResult(new StringWriter()));
        } catch (SAXParseException expected) {
            System.out.println("invalid output");
        }
        try {
            validator.validate(source("<item/>"), new DOMResult());
        } catch (IllegalArgumentException expected) {
            System.out.println("incompatible result");
        }
        try {
            validator.validate(source("<item/>"), new StreamResult());
        } catch (org.xml.sax.SAXException expected) {
            System.out.println("empty result " + expected.getClass().getName());
        }
    }

    static void multiple(SchemaFactory factory) throws Exception {
        String other = "<xs:schema xmlns:xs='http://www.w3.org/2001/XMLSchema' targetNamespace='urn:b'>"
                + "<xs:element name='count' type='xs:boolean'/></xs:schema>";
        String first = XSD.replace("<xs:schema ", "<xs:schema targetNamespace='urn:a' ");
        Validator both = factory.newSchema(new Source[]{source(first), bytes(other)}).newValidator();
        check(both, "<count xmlns='urn:a'>42</count>");
        check(both, "<count xmlns='urn:a'>true</count>");
        check(both, "<count xmlns='urn:b'>true</count>");
        check(both, "<count xmlns='urn:b'>42</count>");
        check(both, "<count xmlns='urn:c'>42</count>");
        check(both, "<count>42</count>");
        Validator mixed = factory.newSchema(new Source[]{source(other), source(XSD)}).newValidator();
        check(mixed, "<count>42</count>");
        check(mixed, "<count xmlns='urn:b'>42</count>");
        Validator duplicate = factory.newSchema(new Source[]{source(XSD),
                source(XSD.replace("count", "second"))}).newValidator();
        check(duplicate, "<count>42</count>");
        check(duplicate, "<second>42</second>");
        check(factory.newSchema(new Source[0]).newValidator(), "<count>42</count>");
        try {
            factory.newSchema(new Source[]{source(first), null});
        } catch (NullPointerException expected) {
            System.out.println("null source");
        }
        try {
            factory.newSchema(new Source[]{source(first), source("<wrong/>")});
        } catch (SAXParseException expected) {
            System.out.println("bad second schema");
        }
    }

    public static void main(String[] args) throws Exception {
        String uri = XMLConstants.W3C_XML_SCHEMA_NS_URI;
        SchemaFactory factory = SchemaFactory.newInstance(uri);
        output(factory);
        multiple(factory);
        System.out.println(factory.isSchemaLanguageSupported(uri));
        System.out.println(factory.isSchemaLanguageSupported("urn:other"));
        try {
            SchemaFactory.newInstance("urn:other");
        } catch (IllegalArgumentException expected) {
            System.out.println("unsupported");
        }
        try {
            factory.newSchema(source("<wrong/>"));
        } catch (SAXParseException expected) {
            System.out.println("bad schema");
        }
        Schema schema = factory.newSchema(bytes(XSD));
        Validator validator = schema.newValidator();
        check(validator, "<count>123</count>");
        check(validator, "<count>word</count>");
        check(validator, "<color>blue</color>");
        check(validator, "<color>red</color>");
        check(validator, "<other/>");
        check(validator, "<count>42</color>");
        check(validator, "<count>7</count>");
        Handler handler = new Handler();
        factory.setErrorHandler(handler);
        System.out.println(factory.getErrorHandler() == handler);
        System.out.println(validator.getErrorHandler() == null);
        validator.setErrorHandler(handler);
        System.out.println(validator.getErrorHandler() == handler);
        check(validator, "<color>blue</color>");
        System.out.println(handler.errors > 0);
        System.out.println(schema.newValidator().getErrorHandler() == null);
        StringWriter recovered = new StringWriter();
        validator.validate(source("<color>blue</color>"), new StreamResult(recovered));
        System.out.println(recovered.toString());
        validator.reset();
        System.out.println(validator.getErrorHandler() == null);
        check(validator, "<color>blue</color>");
        factory.newSchema(new Source[] {source(XSD)}).newValidator().validate(bytes("<count>9</count>"), null);
        System.out.println("byte input valid");
        String namespaced = XSD.replace("<xs:schema ", "<xs:schema targetNamespace='urn:test' ");
        Validator ns = factory.newSchema(source(namespaced)).newValidator();
        check(ns, "<t:color xmlns:t='urn:test'>red</t:color>");
        check(ns, "<t:color xmlns:t='urn:wrong'>red</t:color>");
    }
}

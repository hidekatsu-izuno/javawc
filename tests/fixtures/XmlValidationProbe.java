import java.io.ByteArrayInputStream;
import java.io.StringReader;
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

    public static void main(String[] args) throws Exception {
        String uri = XMLConstants.W3C_XML_SCHEMA_NS_URI;
        SchemaFactory factory = SchemaFactory.newInstance(uri);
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

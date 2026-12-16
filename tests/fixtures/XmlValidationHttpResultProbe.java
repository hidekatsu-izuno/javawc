import java.io.*;
import javax.xml.XMLConstants;
import javax.xml.transform.*;
import javax.xml.transform.stream.*;
import javax.xml.validation.*;
import org.xml.sax.SAXException;

public class XmlValidationHttpResultProbe implements ErrorListener {
    static final String URL = "http://127.0.0.1:1/out";
    public void warning(TransformerException e) { System.out.println("warning"); }
    public void error(TransformerException e) { System.out.println("error"); }
    public void fatalError(TransformerException e) { System.out.println("fatal"); }
    static StreamSource input() { return new StreamSource(new StringReader("<r>hello</r>")); }

    public static void main(String[] args) throws Exception {
        Validator validator = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI)
            .newSchema(new StreamSource(new StringReader("<s:schema xmlns:s='http://www.w3.org/2001/XMLSchema'>"
                + "<s:element name='r' type='s:string'/></s:schema>"))).newValidator();
        Transformer transformer = TransformerFactory.newInstance().newTransformer();
        transformer.setErrorListener(new XmlValidationHttpResultProbe());
        StreamResult target = new StreamResult(URL);
        try {
            validator.validate(input(), target);
            System.out.println("unexpected validation success");
        } catch (SAXException e) {
            System.out.println(e.getClass().getName() + "/" + e.getMessage());
            System.out.println(e.getCause() + "/" + e.getException());
        }
        StringReader reader = new StringReader("<r/>");
        try {
            transformer.transform(new StreamSource(reader), target);
            System.out.println("unexpected transform success");
        } catch (TransformerException e) {
            System.out.println(e.getClass().getName() + "/" + e.getMessage());
            Throwable cause = e.getCause();
            System.out.println(cause == e.getException());
            if (cause != null) System.out.println(cause.getClass().getName() + "/" + cause.getMessage());
        }
        System.out.println("unread " + reader.read());
        StringWriter text = new StringWriter();
        target.setWriter(text);
        validator.validate(input(), target);
        System.out.println(text.toString().contains("<r>hello</r>"));
        target.setWriter(null);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        target.setOutputStream(bytes);
        transformer.transform(input(), target);
        System.out.println(bytes.toString("UTF-8").contains("<r>hello</r>"));
    }
}

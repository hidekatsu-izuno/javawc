import java.io.*;
import java.nio.file.Files;
import javax.xml.XMLConstants;
import javax.xml.transform.*;
import javax.xml.transform.sax.SAXSource;
import javax.xml.transform.stream.*;
import javax.xml.validation.*;
import org.xml.sax.InputSource;

public class XmlValidationFileProbe {
    static File base;

    static File file(String name) {
        return new File(base, name);
    }

    static void show(File path) throws Exception {
        System.out.println(new String(Files.readAllBytes(path.toPath()), "UTF-8"));
    }

    public static void main(String[] args) throws Exception {
        base = new File(args[0]);
        SchemaFactory factory = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        File schema = file("text file.xsd");
        File xml = file("text file.xml");
        Validator validator = factory.newSchema(new StreamSource(schema)).newValidator();
        validator.validate(new StreamSource(xml));
        factory.newSchema(schema).newValidator().validate(new StreamSource(xml));
        factory.newSchema(schema.toURI().toURL()).newValidator().validate(new StreamSource(xml));
        factory.newSchema(XmlValidationFileProbe.class.getResource("/schema.xsd")).newValidator()
                .validate(new StreamSource(XmlValidationFileProbe.class.getResource("/sample.xml").toExternalForm()));
        validator.validate(new SAXSource(new InputSource(xml.toURI().toASCIIString())));
        validator.validate(new StreamSource(xml), new StreamResult(file("copy.xml")));
        show(file("copy.xml"));
        validator.validate(new StreamSource("relative.xml"), new StreamResult("relative-out.xml"));
        show(new File("relative-out.xml"));

        StreamSource source = new StreamSource(new StringReader("<s>stream</s>"));
        source.setSystemId(file("not-used.xml"));
        StringWriter out = new StringWriter();
        StreamResult result = new StreamResult(out);
        result.setSystemId(file("not-used-out.xml"));
        validator.validate(source, result);
        System.out.println(out.toString() + "/" + file("not-used-out.xml").exists());

        for (int i = 0; i < 3; i++) {
            try {
                if (i == 0) validator.validate(new StreamSource(file("missing.xml")));
                if (i == 1) factory.newSchema(new StreamSource(file("missing.xsd")));
                if (i == 2) validator.validate(new StreamSource(xml), new StreamResult(base));
                System.out.println("no exception " + i);
            } catch (Exception e) {
                System.out.println(i + " " + e.getClass().getName());
            }
        }
        validator.validate(new StreamSource(xml), new StreamResult(file("copy.xml")));
        show(file("copy.xml"));
        Transformer t = TransformerFactory.newInstance().newTransformer();
        t.transform(new StreamSource(xml), new StreamResult(file("transformed.xml")));
        show(file("transformed.xml"));
    }
}

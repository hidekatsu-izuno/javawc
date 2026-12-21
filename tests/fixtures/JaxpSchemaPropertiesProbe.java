import javax.xml.XMLConstants;
import javax.xml.validation.SchemaFactory;
import javax.xml.transform.TransformerFactory;
import org.xml.sax.SAXNotRecognizedException;

public class JaxpSchemaPropertiesProbe {
    static SchemaFactory factory() {
        return SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
    }

    static void show(SchemaFactory f) throws Exception {
        try {
            System.out.println("[" + f.getProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA)
                    + "][" + f.getProperty(XMLConstants.ACCESS_EXTERNAL_DTD) + "]");
        } catch (SAXNotRecognizedException e) {
            System.out.println(e.getClass().getName());
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 1) System.setProperty("java.xml.config.file", args[1]);
        SchemaFactory f;
        try {
            f = factory();
        } catch (Throwable e) {
            System.out.println(e.getClass().getName());
            System.out.println(e.getCause() == null ? "null" : e.getCause().getClass().getName());
            return;
        }
        show(f);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        show(f);
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, false);
        show(f);
        f.setProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "jar:file");
        show(f);
        System.setProperty("java.xml.config.file", "missing-after-first-use.properties");
        System.setProperty("javax.xml.accessExternalSchema", "https");
        show(factory());
        System.clearProperty("javax.xml.accessExternalSchema");
        show(factory());
        show(f);
        // A later transformer must reuse the file read by the schema factory,
        // even after the path of the additional file changed.
        TransformerFactory transformer = TransformerFactory.newInstance();
        System.out.println("stylesheet=[" + transformer.getAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET) + "]");
    }
}

import javax.xml.XMLConstants;
import javax.xml.transform.TransformerFactory;
import javax.xml.validation.SchemaFactory;

public class JaxpFactorySelectionProbe {
    static final String XALAN = "com.sun.org.apache.xalan.internal.xsltc.trax.TransformerFactoryImpl";
    static final String XERCES = "com.sun.org.apache.xerces.internal.jaxp.validation.XMLSchemaFactory";

    SchemaFactory schema(String mode) {
        return mode.endsWith("named")
                ? SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI, XERCES, null)
                : SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
    }

    TransformerFactory transform(String mode) {
        return mode.endsWith("named")
                ? TransformerFactory.newInstance(XALAN, null)
                : TransformerFactory.newInstance();
    }

    void run(String mode) {
        for (int i = 0; i < 2; i++) {
            try {
                if (mode.startsWith("schema")) {
                    System.out.println("schema=" + schema(mode).getProperty(XMLConstants.ACCESS_EXTERNAL_SCHEMA));
                } else {
                    System.out.println("stylesheet=" + transform(mode).getAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET));
                }
            } catch (Throwable e) {
                System.out.println(e.getClass().getName());
                System.out.println(e.getCause() == null ? "null" : e.getCause().getClass().getName());
                if (e instanceof NoClassDefFoundError) System.out.println(e.getMessage());
            }
        }
    }

    public static void main(String[] args) {
        new JaxpFactorySelectionProbe().run(args[0]);
    }
}

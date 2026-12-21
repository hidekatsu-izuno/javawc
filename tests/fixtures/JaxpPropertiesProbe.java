import javax.xml.XMLConstants;
import javax.xml.transform.TransformerFactory;
import javax.xml.transform.TransformerConfigurationException;
import javax.xml.transform.stream.StreamSource;
import java.io.StringReader;

public class JaxpPropertiesProbe {
    static final String STYLE = "javax.xml.accessExternalStylesheet";
    static final String DTD = "javax.xml.accessExternalDTD";

    static void show(TransformerFactory f) {
        System.out.println("[" + f.getAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET)
                + "][" + f.getAttribute(XMLConstants.ACCESS_EXTERNAL_DTD) + "]");
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 1) System.setProperty("java.xml.config.file", args[1]);
        System.out.println(System.getProperty(STYLE) + "/" + System.getProperty(DTD));
        TransformerFactory f;
        try {
            f = TransformerFactory.newInstance();
        } catch (Throwable failed) {
            System.out.println(failed.getClass().getName());
            System.out.println(failed.getCause() == null ? "null" : failed.getCause().getClass().getName());
            try {
                show(TransformerFactory.newInstance());
            } catch (Throwable retry) {
                System.out.println(retry.getClass().getName());
            }
            return;
        }
        show(f);
        if (args.length > 0) {
            String sheet = "<xsl:stylesheet version='1.0' xmlns:xsl='http://www.w3.org/1999/XSL/Transform'>"
                    + "<xsl:include href='part.xsl'/></xsl:stylesheet>";
            try {
                f.newTemplates(new StreamSource(new StringReader(sheet), args[0]));
                System.out.println("included");
            } catch (TransformerConfigurationException e) {
                System.out.println("denied");
            }
        }
        f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        show(f);
        f.setAttribute(XMLConstants.ACCESS_EXTERNAL_STYLESHEET, "jar:file");
        show(f);
        System.setProperty("java.xml.config.file", "missing-after-first-use.properties");
        System.setProperty(STYLE, "https");
        show(TransformerFactory.newInstance());
        System.clearProperty(STYLE);
        show(TransformerFactory.newInstance());
        show(f);
    }
}

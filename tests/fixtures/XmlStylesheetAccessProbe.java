import javax.xml.XMLConstants;
import javax.xml.transform.TransformerFactory;

public class XmlStylesheetAccessProbe {
    static final String STYLE = XMLConstants.ACCESS_EXTERNAL_STYLESHEET;
    static final String DTD = XMLConstants.ACCESS_EXTERNAL_DTD;
    static final String SECURE = XMLConstants.FEATURE_SECURE_PROCESSING;
    static final String PROP = "javax.xml.accessExternalStylesheet";

    static void print(TransformerFactory factory) {
        System.out.println(factory.getFeature(SECURE) + ":"
            + factory.getAttribute(STYLE) + ":" + factory.getAttribute(DTD));
    }

    public static void main(String[] args) throws Exception {
        String old = System.clearProperty(PROP);
        try {
            TransformerFactory a = TransformerFactory.newInstance();
            print(a);
            a.setFeature(SECURE, true);
            print(a);
            a.setFeature(SECURE, false);
            print(a);
            a.setAttribute(STYLE, "file, jar:file");
            a.setAttribute(DTD, "file");
            a.setFeature(SECURE, true);
            print(a);
            System.setProperty(PROP, "jar:file");
            TransformerFactory b = TransformerFactory.newInstance();
            System.setProperty(PROP, "file");
            print(b);
            b.setFeature(SECURE, true);
            print(b);
            b.setAttribute(STYLE, "");
            print(b);
            print(a);
            print(TransformerFactory.newInstance());
            try { a.setAttribute(STYLE, Boolean.TRUE); print(a); }
            catch (RuntimeException ex) { System.out.println(ex.getClass().getName()); }
        } finally {
            if (old == null) System.clearProperty(PROP);
            else System.setProperty(PROP, old);
        }
    }
}

import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.*;

public class XmlValidationSettingsProbe {
    static final String SECURE = XMLConstants.FEATURE_SECURE_PROCESSING;
    static final String VALIDATE = "http://xml.org/sax/features/validation";
    static final String SCHEMA = "http://apache.org/xml/features/validation/schema";
    static final String POOL = "http://apache.org/xml/features/internal/validation/schema/use-grammar-pool-only";
    static final String CURRENT = "http://apache.org/xml/properties/dom/current-element-node";
    static final String DTD = XMLConstants.ACCESS_EXTERNAL_DTD;
    static final String XSD = XMLConstants.ACCESS_EXTERNAL_SCHEMA;
    static void settings(SchemaFactory f, Validator v) {
        for (String key : new String[]{SECURE, VALIDATE, SCHEMA, POOL, "unknown", null}) {
            try { System.out.println(v == null ? f.getFeature(key) : v.getFeature(key)); }
            catch (Exception e) { System.out.println(e.getClass().getSimpleName()); }
            try {
                if (v == null) f.setFeature(key, false); else v.setFeature(key, false);
                System.out.println(v == null ? f.getFeature(key) : v.getFeature(key));
            } catch (Exception e) { System.out.println(e.getClass().getSimpleName()); }
        }
        for (String key : new String[]{DTD, XSD, CURRENT, "unknown", null}) {
            try { System.out.println(v == null ? f.getProperty(key) : v.getProperty(key)); }
            catch (Exception e) { System.out.println(e.getClass().getSimpleName()); }
            try {
                if (v == null) f.setProperty(key, "file"); else v.setProperty(key, "file");
                System.out.println("set");
                System.out.println(v == null ? f.getProperty(key) : v.getProperty(key));
            } catch (Exception e) { System.out.println(e.getClass().getSimpleName()); }
        }
    }
    public static void main(String[] args) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        for (String key : new String[]{StreamSource.FEATURE, javax.xml.transform.sax.SAXSource.FEATURE,
                javax.xml.transform.dom.DOMSource.FEATURE, javax.xml.transform.stax.StAXSource.FEATURE}) {
            try { System.out.println(f.getFeature(key)); }
            catch (Exception e) { System.out.println(e.getClass().getSimpleName()); }
            try { f.setFeature(key, true); }
            catch (Exception e) { System.out.println(e.getClass().getSimpleName()); }
        }
        Schema s = f.newSchema(new StreamSource(new StringReader(
            "<xs:schema xmlns:xs='http://www.w3.org/2001/XMLSchema'><xs:element name='r'/></xs:schema>")));
        System.out.println("factory");
        settings(f, null);
        System.out.println("compiled");
        Validator v = s.newValidator();
        settings(null, v);
        v.reset();
        System.out.println("reset secure " + v.getFeature(SECURE));
        System.out.println("dynamic");
        settings(null, f.newSchema().newValidator());
    }
}

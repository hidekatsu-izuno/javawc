import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.SchemaFactory;
import javax.xml.validation.Validator;
import org.xml.sax.SAXException;

public class XmlValidatorResetProbe {
    private static final String ACCESS = XMLConstants.ACCESS_EXTERNAL_SCHEMA;
    private static final String SECURE = XMLConstants.FEATURE_SECURE_PROCESSING;
    private static final String XML = "<n xmlns:i='http://www.w3.org/2001/XMLSchema-instance' "
            + "i:noNamespaceSchemaLocation='child.xsd'>42</n>";

    static void test(String mode, String base) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        if (mode.equals("reset-denied")) f.setProperty(ACCESS, "");
        if (mode.equals("reset-snapshot")) {
            f.setFeature(SECURE, false);
            f.setProperty(ACCESS, "file");
        }
        Validator validator = f.newSchema().newValidator();
        switch (mode) {
            case "secure": validator.setFeature(SECURE, true); break;
            case "blocked": validator.setProperty(ACCESS, ""); break;
            case "reset-default": validator.setProperty(ACCESS, ""); validator.reset(); break;
            case "reset-denied": validator.setProperty(ACCESS, "file"); validator.reset(); break;
            case "reset-secure": validator.setFeature(SECURE, true); validator.reset(); break;
            case "reset-snapshot":
                boolean initial = validator.getFeature(SECURE);
                f.setProperty(ACCESS, "");
                f.setFeature(SECURE, true);
                validator.setProperty(ACCESS, "");
                validator.setFeature(SECURE, !initial);
                validator.reset();
                validator.reset();
                if (validator.getFeature(SECURE) != initial) {
                    System.out.println(mode + " changed feature");
                    return;
                }
                break;
            case "untouched": validator.reset(); break;
            case "null": validator.setProperty(ACCESS, null); break;
            case "override": validator.setProperty(ACCESS, "file"); validator.setFeature(SECURE, true); break;
            default: throw new AssertionError(mode);
        }
        try {
            validator.validate(new StreamSource(new StringReader(XML), base + "input.xml"));
            System.out.println(mode + " accepted");
        } catch (SAXException e) {
            System.out.println(mode + " rejected");
        } catch (NullPointerException e) {
            System.out.println(mode + " NullPointerException");
        }
    }

    public static void main(String[] args) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI);
        try { f.setProperty(ACCESS, Integer.valueOf(1)); }
        catch (ClassCastException e) { System.out.println("factory type checked"); }
        try { f.newSchema().newValidator().setProperty(ACCESS, Integer.valueOf(1)); }
        catch (ClassCastException e) { System.out.println("validator type checked"); }
        try { f.newSchema().newValidatorHandler().setProperty(ACCESS, Integer.valueOf(1)); }
        catch (ClassCastException e) { System.out.println("handler type checked"); }
        for (String mode : new String[]{"secure", "blocked", "untouched", "null", "override",
                "reset-default", "reset-denied", "reset-secure", "reset-snapshot"}) {
            test(mode, args[0]);
        }
    }
}

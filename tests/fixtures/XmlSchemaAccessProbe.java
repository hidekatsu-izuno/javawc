import java.io.StringReader;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.SchemaFactory;
import javax.xml.validation.Validator;
import org.xml.sax.SAXException;

public class XmlSchemaAccessProbe {
    static final String XSD = XMLConstants.W3C_XML_SCHEMA_NS_URI;
    static final String ACCESS = XMLConstants.ACCESS_EXTERNAL_SCHEMA;
    static final String ROOT = "<xs:schema xmlns:xs='" + XSD + "'>"
            + "<xs:include schemaLocation='child.xsd'/></xs:schema>";
    static final String INSTANCE = "<n xmlns:xsi='http://www.w3.org/2001/XMLSchema-instance' "
            + "xsi:noNamespaceSchemaLocation='child.xsd'>42</n>";

    static final String IMPORT = "<xs:schema xmlns:xs='" + XSD + "'>"
            + "<xs:import namespace='urn:child' schemaLocation='named.xsd'/></xs:schema>";
    static final String NAMED = "<n xmlns='urn:child' xmlns:xsi='http://www.w3.org/2001/XMLSchema-instance' "
            + "xsi:schemaLocation='urn:child named.xsd'>42</n>";

    static StreamSource source(String input, String base) {
        StreamSource source = new StreamSource(new StringReader(input));
        source.setSystemId(base + "root.xml");
        return source;
    }

    static void check(String label, String base, String policy, boolean dynamic) throws Exception {
        check(label, base, policy, dynamic, false);
    }

    static void check(String label, String base, String policy, boolean dynamic, boolean named) throws Exception {
        SchemaFactory f = SchemaFactory.newInstance(XSD);
        if ("secure".equals(policy)) f.setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true);
        else if (policy != null) f.setProperty(ACCESS, policy);
        try {
            if (dynamic) {
                Validator v = f.newSchema().newValidator();
                v.setResourceResolver((type, ns, pub, sys, parent) -> null);
                v.validate(source(named ? NAMED : INSTANCE, base));
            } else {
                f.setResourceResolver((type, ns, pub, sys, parent) -> null);
                f.newSchema(source(named ? IMPORT : ROOT, base)).newValidator()
                        .validate(source(named ? "<n xmlns='urn:child'>42</n>" : "<n>42</n>", base));
            }
            System.out.println(label + " ok");
        } catch (SAXException ex) {
            System.out.println(label + " rejected");
        }
    }

    public static void main(String[] args) throws Exception {
        String base = args[0];
        String protocol = args[1];
        check("include", base, protocol, false);
        check("deny", base, "", false);
        check("secure", base, "secure", false);
        check("hint", base, protocol, true);
        check("deny-hint", base, "", true);
        check("import", base, protocol, false, true);
        check("deny-import", base, "", false, true);
        check("named", base, protocol, true, true);
        check("deny-named", base, "", true, true);
        System.setProperty("javax.xml.accessExternalSchema", "");
        check("system", base, null, false);
        check("override", base, protocol, false);
    }
}

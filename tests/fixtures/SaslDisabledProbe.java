import java.security.Security;
import java.util.Arrays;
import java.util.Enumeration;
import javax.security.sasl.*;

public class SaslDisabledProbe {
    public static void main(String[] args) throws Exception {
        String key = "jdk.sasl.disabledMechanisms";
        System.out.println("".equals(Security.getProperty(key)));
        Security.setProperty(key, "  , PLAIN ,\tCRAM-MD5 , external, EXTERNAL2, PLAIN, ");
        Enumeration<SaslClientFactory> factories = Sasl.getSaslClientFactories();
        Security.setProperty(key, "EXTERNAL");
        // Direct factories still advertise the disabled names.
        boolean plain = false;
        while (factories.hasMoreElements()) {
            if (Arrays.asList(factories.nextElement().getMechanismNames(null)).contains("PLAIN")) {
                plain = true;
                break;
            }
        }
        System.out.println(plain);
        // A null handler would throw if the disabled mechanisms reached a factory.
        System.out.println(Sasl.createSaslServer("CRAM-MD5", "demo", "local", null, null) == null);
        System.out.println(Sasl.createSaslClient(new String[]{"PLAIN", "CRAM-MD5"}, null,
            "demo", "local", null, null) == null);
        System.out.println(Sasl.createSaslClient(new String[]{"PLAIN", "EXTERNAL"}, null,
            "demo", "local", null, null).getMechanismName());
    }
}

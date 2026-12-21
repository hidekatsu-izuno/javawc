import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.security.KeyStore;
import javax.security.sasl.Sasl;

public class SecuritySettingsUseProbe {
    public static void main(String[] args) throws Exception {
        System.out.println("EXTERNAL disabled=" + (Sasl.createSaslClient(
            new String[]{"EXTERNAL"}, null, "demo", "localhost", null, null) == null));
        load("JKS", "PKCS12");
        load("PKCS12", "JKS");
    }

    static void load(String from, String to) throws Exception {
        KeyStore source = KeyStore.getInstance(from);
        char[] password = "fixture".toCharArray();
        source.load(null, password);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        source.store(bytes, password);
        KeyStore target = KeyStore.getInstance(to);
        try {
            target.load(new ByteArrayInputStream(bytes.toByteArray()), password);
            System.out.println(from + " to " + to + "=" + target.size());
        } catch (IOException ex) {
            System.out.println(from + " to " + to + "=disabled");
        }
    }
}

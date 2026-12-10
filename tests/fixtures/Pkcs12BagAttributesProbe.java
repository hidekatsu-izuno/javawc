import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.security.KeyStore;
import java.security.PKCS12Attribute;
import java.security.cert.Certificate;
import java.util.Collections;
import java.util.Set;
import java.util.TreeMap;

public class Pkcs12BagAttributesProbe {
    private static final char[] STORE = "changeit".toCharArray();
    private static final char[] KEY = "keypass".toCharArray();

    private static void print(String label, KeyStore.Entry entry) {
        TreeMap<String, String> values = new TreeMap<>();
        for (KeyStore.Entry.Attribute attribute : entry.getAttributes()) {
            String value = attribute.getValue();
            if (attribute.getName().equals("1.2.840.113549.1.9.21")) {
                value = value.startsWith("54:69:6d:65:20") ? "time" : value;
            }
            values.put(attribute.getName(), value);
        }
        System.out.println(label + "=" + values);
    }

    public static void main(String[] args) throws Exception {
        KeyStore p12 = KeyStore.getInstance("PKCS12");
        if (args[0].equals("write")) {
            KeyStore jks = KeyStore.getInstance("JKS");
            try (InputStream fixture = Pkcs12BagAttributesProbe.class.getResourceAsStream("/sample.jks")) {
                jks.load(fixture, STORE);
            }
            p12.load(null, STORE);
            Set<KeyStore.Entry.Attribute> attributes =
                    Collections.<KeyStore.Entry.Attribute>singleton(new PKCS12Attribute("1.3.6.1.4.1.55555.1", "[provenance, ab:cd]"));
            Certificate cert = jks.getCertificate("trusted");
            KeyStore.PrivateKeyEntry key =
                    (KeyStore.PrivateKeyEntry) jks.getEntry("server-key", new KeyStore.PasswordProtection(KEY));
            p12.setEntry("MiXeD", new KeyStore.TrustedCertificateEntry(cert, attributes), null);
            p12.setEntry("MiXeD-Key", new KeyStore.PrivateKeyEntry(
                    key.getPrivateKey(), key.getCertificateChain(), attributes), new KeyStore.PasswordProtection(KEY));
            print("in-memory-cert", p12.getEntry("mixed", null));
            print("in-memory-key", p12.getEntry("mixed-key", new KeyStore.PasswordProtection(KEY)));
            try (FileOutputStream output = new FileOutputStream(args[1])) {
                p12.store(output, STORE);
            }
        }
        try (FileInputStream input = new FileInputStream(args[1])) {
            p12.load(input, STORE);
        }
        if (args.length > 2) {
            try (FileOutputStream output = new FileOutputStream(args[2])) {
                p12.store(output, STORE);
            }
        }
        print("trusted", p12.getEntry("mixed", null));
        print("private", p12.getEntry("mixed-key", new KeyStore.PasswordProtection(KEY)));
    }
}

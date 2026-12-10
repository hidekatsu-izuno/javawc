import java.io.InputStream;
import java.security.KeyStore;
import java.security.KeyStore.Entry;
import java.security.KeyStore.PasswordProtection;
import java.security.KeyStore.PrivateKeyEntry;
import java.security.KeyStore.ProtectionParameter;
import java.security.KeyStore.TrustedCertificateEntry;
import java.security.cert.Certificate;
import java.security.cert.X509Certificate;
import java.util.HashSet;
import java.util.Set;

public class KeyStoreEntryProbe {
    private static final class Unknown implements ProtectionParameter {}

    private static final class Marker implements Entry.Attribute {
        public String getName() { return "marker"; }
        public String getValue() { return "value"; }
    }

    private interface Checked {
        void run() throws Exception;
    }

    private static void error(String label, Checked operation) {
        try {
            operation.run();
            System.out.println(label + "=none");
        } catch (Exception error) {
            System.out.println(label + "=" + error.getClass().getSimpleName() + ":" + error.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        KeyStore store = KeyStore.getInstance("JKS");
        error("null", () -> store.getEntry(null, null));
        error("unloaded", () -> store.getEntry("trusted", null));
        try (InputStream fixture = KeyStoreEntryProbe.class.getResourceAsStream("/sample.jks")) {
            store.load(fixture, "changeit".toCharArray());
        }

        PasswordProtection good = new PasswordProtection("keypass".toCharArray());
        PasswordProtection absent = new PasswordProtection(null);
        TrustedCertificateEntry trusted = (TrustedCertificateEntry) store.getEntry("trusted", null);
        PrivateKeyEntry key = (PrivateKeyEntry) store.getEntry("SERVER-KEY", good);
        Certificate[] chain = key.getCertificateChain();

        System.out.println("trusted=" + trusted.getTrustedCertificate().equals(store.getCertificate("TRUSTED"))
                + ":" + trusted.getAttributes().size());
        System.out.println("key=" + key.getPrivateKey().getAlgorithm() + ":" + chain.length
                + ":" + (chain != key.getCertificateChain()) + ":" + (chain[0] == key.getCertificate()));
        System.out.println("types=" + store.entryInstanceOf("server-key", PrivateKeyEntry.class)
                + ":" + store.entryInstanceOf("trusted", TrustedCertificateEntry.class)
                + ":" + store.entryInstanceOf("trusted", Entry.class));
        System.out.println("missing=" + (store.getEntry("missing", new Unknown()) == null));

        error("required", () -> store.getEntry("server-key", null));
        error("trusted-protection", () -> store.getEntry("trusted", good));
        error("other", () -> store.getEntry("server-key", new Unknown()));
        error("private-null", () -> new PrivateKeyEntry(null, chain));
        error("private-empty", () -> new PrivateKeyEntry(key.getPrivateKey(), new Certificate[0]));
        error("trusted-null", () -> new TrustedCertificateEntry(null));
        error("private-set-null", () -> store.setEntry("bad", key, null));
        error("trusted-set-password", () -> store.setEntry("bad", trusted, good));

        store.setEntry("trusted-copy", trusted, absent);
        store.setEntry("key-copy", key, good);
        System.out.println("copies=" + store.entryInstanceOf("key-copy", PrivateKeyEntry.class)
                + ":" + store.entryInstanceOf("trusted-copy", TrustedCertificateEntry.class));

        Marker marker = new Marker();
        Set<Entry.Attribute> attributes = new HashSet<>();
        attributes.add(marker);
        PrivateKeyEntry copy = new PrivateKeyEntry(key.getPrivateKey(), chain, attributes);
        TrustedCertificateEntry trustedCopy = new TrustedCertificateEntry(trusted.getTrustedCertificate(), attributes);
        attributes.clear();
        chain[0] = null;
        System.out.println("snapshots=" + (copy.getCertificateChain() instanceof X509Certificate[])
                + ":" + (copy.getCertificate() != null) + ":" + copy.getAttributes().contains(marker)
                + ":" + trustedCopy.getAttributes().contains(marker));
        error("read-only", () -> copy.getAttributes().add(new Marker()));
    }
}

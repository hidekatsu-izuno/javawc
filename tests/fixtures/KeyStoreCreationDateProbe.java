import java.io.*;
import java.security.*;
import java.security.cert.Certificate;
import java.util.Date;

public class KeyStoreCreationDateProbe {
    private static final char[] STORE_PASSWORD = "changeit".toCharArray();
    private static final char[] KEY_PASSWORD = "keypass".toCharArray();

    private static KeyStore read(String type, String file, char[] password) throws Exception {
        KeyStore store = KeyStore.getInstance(type);
        try (InputStream stream = KeyStoreCreationDateProbe.class.getResourceAsStream(file)) {
            store.load(stream, password);
        }
        return store;
    }

    private static KeyStore roundTrip(KeyStore store) throws Exception {
        ByteArrayOutputStream stream = new ByteArrayOutputStream();
        store.store(stream, STORE_PASSWORD);
        KeyStore read = KeyStore.getInstance(store.getType());
        read.load(new ByteArrayInputStream(stream.toByteArray()), STORE_PASSWORD);
        return read;
    }

    public static void main(String[] args) throws Exception {
        try {
            KeyStore.getInstance("JKS").getCreationDate("known");
        } catch (KeyStoreException expected) {
            System.out.println("uninitialized=" + expected.getMessage());
        }
        KeyStore jks = read("JKS", "/sample.jks", STORE_PASSWORD);
        Date keyDate = jks.getCreationDate("server-key");
        Date trustedDate = jks.getCreationDate("trusted");
        System.out.println("fixture=" + keyDate.getTime() + ":" + trustedDate.getTime());
        Date defensive = jks.getCreationDate("SERVER-KEY");
        defensive.setTime(0);
        System.out.println("defensive=" + (defensive != keyDate) + ":" + jks.getCreationDate("SERVER-KEY").equals(keyDate));
        System.out.println("missing=" + (jks.getCreationDate("missing") == null));
        KeyStore reloaded = roundTrip(jks);
        System.out.println("jks-reload=" + reloaded.getCreationDate("server-key").equals(keyDate)
                + ":" + reloaded.getCreationDate("trusted").equals(trustedDate));

        KeyStore exact = KeyStore.getInstance("CaseExactJKS", "SUN");
        exact.load(null, STORE_PASSWORD);
        Certificate trusted = jks.getCertificate("trusted");
        exact.setCertificateEntry("MiXeD", trusted);
        exact.setCertificateEntry("mixed", trusted);
        System.out.println("case-exact=" + exact.getType() + ":" + exact.size()
                + ":" + (exact.getCreationDate("MiXeD") != null) + ":" + (exact.getCreationDate("MIXED") == null));
        reloaded = roundTrip(exact);
        System.out.println("case-reload=" + reloaded.getCreationDate("MiXeD").equals(exact.getCreationDate("MiXeD")));
        exact.deleteEntry("mixed");
        System.out.println("case-delete=" + exact.containsAlias("MiXeD") + ":" + (exact.getCreationDate("mixed") == null));

        KeyStore p12 = KeyStore.getInstance("PKCS12");
        p12.load(null, STORE_PASSWORD);
        long before = System.currentTimeMillis();
        p12.setKeyEntry("MixedPrivate", jks.getKey("server-key", KEY_PASSWORD), KEY_PASSWORD,
                jks.getCertificateChain("server-key"));
        long created = p12.getCreationDate("MIXEDPRIVATE").getTime();
        System.out.println("pkcs12-created=" + (created >= before && created <= System.currentTimeMillis()));
        reloaded = roundTrip(p12);
        System.out.println("pkcs12-reload=" + reloaded.getCreationDate("mixedprivate").equals(new Date(created))
                + ":" + reloaded.getKey("MixedPrivate", KEY_PASSWORD).getAlgorithm());
    }
}

import java.io.*;
import java.security.*;
import java.security.cert.Certificate;
import java.util.Collections;
public class JksFixtureProbe {
    static final char[] STORE = "changeit".toCharArray();
    static final char[] KEY = "keypass".toCharArray();
    static InputStream fixture() { return JksFixtureProbe.class.getResourceAsStream("/sample.jks"); }
    static void print(KeyStore store) throws Exception {
        System.out.println("store=" + store.getType() + ":" + store.getProvider().getName()
                + ":" + store.size());
        System.out.println("aliases=" + Collections.list(store.aliases()).contains("server-key")
                + ":" + store.isKeyEntry("SERVER-KEY") + ":" + store.isCertificateEntry("TRUSTED"));
        System.out.println("key=" + store.getKey("Server-Key", KEY).getAlgorithm()
                + ":" + store.getCertificateChain("SERVER-KEY").length);
    }
    public static void main(String[] args) throws Exception {
        KeyStore store = KeyStore.getInstance("JkS");
        store.load(fixture(), STORE);
        print(store);
        if (args.length != 0 && args[0].equals("inspect")) {
            try (InputStream in = new FileInputStream(args[1])) {
                store.load(in, STORE);
            }
            System.out.println("inspect=" + store.size() + ":" + store.getKey("copy", KEY).getAlgorithm());
            return;
        }
        try { store.getKey("server-key", "wrong".toCharArray()); }
        catch (UnrecoverableKeyException e) { System.out.println("key-password=" + e.getMessage()); }
        try { KeyStore.getInstance("JKS").load(fixture(), "wrong".toCharArray()); }
        catch (IOException e) { System.out.println("store-password=" + e.getMessage() + ":" +
                e.getCause().getClass().getName()); }
        KeyStore unchecked = KeyStore.getInstance("JKS");
        unchecked.load(fixture(), null);
        System.out.println("unchecked=" + unchecked.size());
        Key key = store.getKey("server-key", KEY);
        Certificate[] chain = store.getCertificateChain("server-key");
        store.setKeyEntry("COPY", key, KEY, chain);
        store.deleteEntry("SERVER-KEY");
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        store.store(bytes, STORE);
        KeyStore restored = KeyStore.getInstance("JKS");
        restored.load(new ByteArrayInputStream(bytes.toByteArray()), STORE);
        System.out.println("roundtrip=" + restored.size() + ":" + restored.getKey("copy", KEY).getAlgorithm()
                + ":" + restored.getCertificate("trusted").equals(store.getCertificate("trusted")));
        char[] nonAscii = {'x', (char) 0, (char) 0xd83d, (char) 0xde80};
        restored.setCertificateEntry("Émoji-🚀", store.getCertificate("trusted"));
        restored.setKeyEntry("unicode-key", key, nonAscii, chain);
        ByteArrayOutputStream special = new ByteArrayOutputStream();
        restored.store(special, nonAscii);
        restored.load(new ByteArrayInputStream(special.toByteArray()), nonAscii);
        System.out.println("utf=" + restored.containsAlias("émoji-🚀") + ":" + restored.getKey("unicode-key", nonAscii).getAlgorithm());
        if (args.length != 0) {
            try (OutputStream out = new FileOutputStream(args[0])) { bytes.writeTo(out); }
        }
    }
}

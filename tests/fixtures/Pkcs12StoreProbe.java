import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.security.KeyStore;
import java.security.PrivateKey;
import java.security.UnrecoverableKeyException;
import java.security.cert.Certificate;
import java.util.Arrays;

public final class Pkcs12StoreProbe {
    private static class CountingOutput extends ByteArrayOutputStream {
        int writes;
        int flushes;
        int closes;

        @Override public void write(byte[] bytes) throws IOException {
            writes++;
            super.write(bytes);
        }

        @Override public void flush() { flushes++; }
        @Override public void close() { closes++; }
    }

    private static void verify(KeyStore store, Certificate expected) throws Exception {
        System.out.println(store.size() + ":" + store.isKeyEntry("MIXED") + ":" + store.isKeyEntry("Alt")
                + ":" + store.isCertificateEntry("TRUSTED") + ":" + store.getCertificate("trusted").equals(expected));
        PrivateKey first = (PrivateKey) store.getKey("Mixed", "keypass1".toCharArray());
        PrivateKey second = (PrivateKey) store.getKey("alt", "keypass2".toCharArray());
        System.out.println(first.getAlgorithm() + ":" + first.getFormat() + ":"
                + Arrays.equals(first.getEncoded(), second.getEncoded()) + ":"
                + store.getCertificateChain("Mixed").length + ":" + store.getCertificate("alt").equals(expected));
        try {
            store.getKey("mixed", "wrong".toCharArray());
        } catch (UnrecoverableKeyException error) {
            System.out.println(error.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws Exception {
        KeyStore fixture = KeyStore.getInstance("PKCS12");
        try (InputStream input = Pkcs12StoreProbe.class.getResourceAsStream("/fixture.p12")) {
            fixture.load(input, "fixturepass".toCharArray());
        }
        Certificate expected = fixture.getCertificate("original");
        char[] password = args.length > 2 && "empty".equals(args[2])
                ? new char[0] : "containerpass".toCharArray();
        KeyStore store = KeyStore.getInstance("PKCS12");
        if (args[0].equals("read")) {
            try (InputStream input = new FileInputStream(args[1])) { store.load(input, password); }
            verify(store, expected);
            return;
        }
        store.load(null, null);
        Certificate[] chain = fixture.getCertificateChain("original");
        PrivateKey key = (PrivateKey) fixture.getKey("original", "fixturepass".toCharArray());
        store.setKeyEntry("Mixed", key, "keypass1".toCharArray(), chain);
        store.setKeyEntry("Alt", key, "keypass2".toCharArray(), chain);
        store.setCertificateEntry("Trusted", expected);
        CountingOutput output = new CountingOutput();
        store.store(output, password);
        System.out.println(output.writes + ":" + output.flushes + ":" + output.closes);
        byte[] encoded = output.toByteArray();
        try (FileOutputStream file = new FileOutputStream(args[1])) { file.write(encoded); }
        KeyStore reopened = KeyStore.getInstance("PKCS12");
        reopened.load(new ByteArrayInputStream(encoded), password);
        verify(reopened, expected);
        try {
            reopened.load(new ByteArrayInputStream(encoded), "wrong".toCharArray());
        } catch (IOException error) {
            System.out.println(error.getClass().getSimpleName());
        }
    }
}

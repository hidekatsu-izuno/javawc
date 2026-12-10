import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.security.KeyStore;
import java.security.KeyStoreException;
import java.security.PublicKey;
import java.security.cert.Certificate;
import java.security.cert.CertificateEncodingException;

public class KeyStoreCertificateAliasProbe {
    private static final char[] PASSWORD = "changeit".toCharArray();

    private static final class EncodedCertificate extends Certificate {
        private final byte[] encoding;

        EncodedCertificate(byte[] encoding) {
            super("fixture");
            this.encoding = encoding;
        }

        public byte[] getEncoded() throws CertificateEncodingException {
            if (encoding == null) {
                throw new CertificateEncodingException("fixture");
            }
            return encoding.clone();
        }

        public void verify(PublicKey key) {}
        public void verify(PublicKey key, String provider) {}
        public PublicKey getPublicKey() { return null; }
        public String toString() { return "fixture"; }
    }

    public static void main(String[] args) throws Exception {
        KeyStore fixture = KeyStore.getInstance("JKS");
        try {
            fixture.getCertificateAlias(null);
        } catch (KeyStoreException expected) {
            System.out.println("uninitialized=" + expected.getMessage());
        }
        try (InputStream input = KeyStoreCertificateAliasProbe.class.getResourceAsStream("/sample.jks")) {
            fixture.load(input, PASSWORD);
        }
        Certificate trusted = fixture.getCertificate("trusted");
        Certificate leaf = fixture.getCertificate("server-key");
        System.out.println("aliases=" + fixture.getCertificateAlias(trusted) + ":" + fixture.getCertificateAlias(leaf));

        KeyStore store = KeyStore.getInstance("PKCS12");
        store.load(null, PASSWORD);
        store.setCertificateEntry("MixedAlias", trusted);
        System.out.println("value=" + store.getCertificateAlias(new EncodedCertificate(trusted.getEncoded())));
        System.out.println("misses=" + (store.getCertificateAlias(null) == null)
                + ":" + (store.getCertificateAlias(new EncodedCertificate(new byte[]{1, 2})) == null)
                + ":" + (store.getCertificateAlias(new EncodedCertificate(null)) == null));

        ByteArrayOutputStream output = new ByteArrayOutputStream();
        store.store(output, PASSWORD);
        KeyStore domain = KeyStore.getInstance("DKS");
        domain.load(new ByteArrayInputStream(output.toByteArray()), PASSWORD);
        System.out.println("domain=" + domain.aliases().nextElement() + ":" + domain.getCertificateAlias(trusted)
                + ":" + (domain.getCreationDate("mixedalias") != null));
    }
}

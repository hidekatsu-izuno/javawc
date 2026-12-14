import javax.security.cert.*;
import java.security.PublicKey;
@SuppressWarnings("removal")
public class LegacyCertificateProbe {
    static class Value extends Certificate {
        final byte[] der;
        Value(byte[] value) { der = value; }
        public byte[] getEncoded() throws CertificateEncodingException {
            if (der == null) throw new CertificateEncodingException("encoding");
            return der.clone();
        }
        public void verify(PublicKey key) {}
        public void verify(PublicKey key, String provider) {}
        public PublicKey getPublicKey() { return null; }
        public String toString() { return "test"; }
    }
    public static void main(String[] args) throws Exception {
        Certificate a = new Value(new byte[]{1,2,-3});
        Certificate b = new Value(new byte[]{1,2,-3});
        Certificate bad = new Value(null);
        System.out.println(a.equals(a) + " " + a.equals(b) + " " + a.equals(null) + " " + bad.equals(a));
        System.out.println(a.hashCode() + " " + bad.hashCode());
        for (int n = 0; n < 2; n++) {
            try {
                if (n == 0) X509Certificate.getInstance(new byte[]{1,2});
                else X509Certificate.getInstance(new java.io.ByteArrayInputStream(new byte[0]));
            } catch (CertificateException e) { System.out.println("invalid"); }
        }
        System.out.println(new CertificateExpiredException("expired").getMessage());
        System.out.println(new CertificateNotYetValidException("early").getMessage());
        System.out.println(new CertificateParsingException("parse").getMessage());
    }
}

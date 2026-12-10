import java.security.PublicKey;
import java.security.cert.*;
public class CertificateValueProbe {
    static class Value extends Certificate {
        final byte[] bytes;
        int calls;
        Value(String type, byte[] bytes) { super(type); this.bytes = bytes; }
        public byte[] getEncoded() throws CertificateEncodingException {
            calls++;
            if (bytes == null) throw new CertificateEncodingException("fixture");
            return bytes;
        }
        public void verify(PublicKey key) {}
        public void verify(PublicKey key, String provider) {}
        public PublicKey getPublicKey() { return null; }
        public String toString() { return "fixture"; }
    }
    public static void main(String[] args) throws Exception {
        Value a = new Value("fixture", new byte[]{1, -4, 8});
        Value b = new Value(null, new byte[]{1, -4, 8});
        Value bad = new Value("fixture", null);
        System.out.println("type=" + a.getType() + ":" + b.getType());
        System.out.println("equal=" + a.equals(a) + ":" + a.equals(b) + ":" + b.equals(a)
                + ":" + a.equals(null) + ":" + a.equals(bad) + ":" + bad.equals(a));
        System.out.println("calls=" + a.calls + ":" + b.calls + ":" + bad.calls);
        System.out.println("hash=" + a.hashCode() + ":" + a.hashCode()
                + ":" + bad.hashCode() + ":" + bad.hashCode());
        System.out.println("cached=" + a.calls + ":" + bad.calls);
        Certificate cert = CertificateFactory.getInstance("X.509")
                .generateCertificate(CertificateValueProbe.class.getResourceAsStream("/actual.cer"));
        Value proxy = new Value("X.509", cert.getEncoded());
        System.out.println("native=" + cert.getType() + ":" + cert.equals(proxy) + ":"
                + proxy.equals(cert) + ":" + (cert.hashCode() == proxy.hashCode()));
    }
}

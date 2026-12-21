import java.security.NoSuchAlgorithmException;
import java.security.NoSuchProviderException;
import java.security.Provider;
import java.security.PublicKey;
import java.security.Security;
import java.security.cert.Certificate;
import java.security.cert.CertificateFactory;
import java.security.cert.X509Certificate;

public class CertificateVerifyProviderProbe {
    public static void main(String[] args) throws Exception {
        Certificate cert = CertificateFactory.getInstance("X.509")
                .generateCertificate(CertificateVerifyProviderProbe.class.getResourceAsStream("/actual.cer"));
        X509Certificate x509 = (X509Certificate) cert;
        PublicKey key = x509.getPublicKey();
        Provider provider = Security.getProvider("SunEC");
        if (provider == null) throw new AssertionError("missing EC provider");
        cert.verify(key, "SunEC");
        cert.verify(key, provider);
        x509.verify(key, provider);
        cert.verify(key, (String) null);
        cert.verify(key, "");
        cert.verify(key, (Provider) null);
        System.out.println("verified");
        System.out.println((x509.getIssuerUniqueID() == null) + ":" + (x509.getSubjectUniqueID() == null));
        System.out.println(cert.toString().contains("javawc.test"));
        try {
            cert.verify(key, "no-such-provider");
            throw new AssertionError("missing provider accepted");
        } catch (NoSuchProviderException expected) {
            System.out.println("unknown provider");
        }
        try {
            cert.verify(key, Security.getProvider("SunRsaSign"));
            throw new AssertionError("unsupported signature accepted");
        } catch (NoSuchAlgorithmException expected) {
            System.out.println("wrong provider");
        }
        try {
            new CertificateValueProbe.Value("fixture", new byte[0]).verify(key, provider);
            throw new AssertionError("base implementation");
        } catch (UnsupportedOperationException expected) {
            System.out.println("unsupported");
        }
    }
}

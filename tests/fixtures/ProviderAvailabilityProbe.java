import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.KeyPairGenerator;
import java.security.MessageDigest;
import java.security.Provider;
import java.security.Signature;
import javax.crypto.Cipher;
import javax.crypto.Mac;
import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.SSLContext;
import javax.net.ssl.TrustManagerFactory;

public class ProviderAvailabilityProbe {
    interface Lookup { Provider get() throws GeneralSecurityException; }
    static void check(String type, Lookup lookup) {
        try {
            System.out.println(type + "=" + lookup.get().getName());
        } catch (GeneralSecurityException | java.security.ProviderException e) {
            System.out.println(type + "=" + e.getClass().getName());
        }
    }
    public static void main(String[] args) {
        check("digest", () -> MessageDigest.getInstance("SHA-256").getProvider());
        check("rsa", () -> KeyFactory.getInstance("RSA").getProvider());
        check("ec", () -> Signature.getInstance("SHA256withECDSA").getProvider());
        check("jsse-rsa", () -> KeyFactory.getInstance("RSA", "SunJSSE").getProvider());
        check("jsse-generator", () -> KeyPairGenerator.getInstance("RSA", "SunJSSE").getProvider());
        check("jsse-pss", () -> KeyFactory.getInstance("RSASSA-PSS", "SunJSSE").getProvider());
        check("jsse-sha1", () -> Signature.getInstance("SHA1withRSA", "SunJSSE").getProvider());
        check("jsse-sha256", () -> Signature.getInstance("SHA256withRSA", "SunJSSE").getProvider());
        // Without SUN, OpenJDK 8 aborts initialization of the JCE classes.
        if (args.length != 0) return;
        try {
            Mac.getInstance("HmacSHA256");
            System.out.println("mac-construction=created");
        } catch (GeneralSecurityException | java.security.ProviderException e) {
            System.out.println("mac-construction=" + e.getClass().getName());
        }
        check("mac", () -> Mac.getInstance("HmacSHA256").getProvider());
        check("cipher", () -> Cipher.getInstance("AES").getProvider());
        check("tls", () -> SSLContext.getInstance("TLS").getProvider());
        check("keymanager", () -> KeyManagerFactory.getInstance("SunX509").getProvider());
        check("trustmanager", () -> TrustManagerFactory.getInstance("PKIX").getProvider());
        check("explicit-keymanager", () -> KeyManagerFactory.getInstance("SunX509", "SUN").getProvider());
        check("explicit-mac", () -> Mac.getInstance("HmacSHA256", "SunEC").getProvider());
    }
}

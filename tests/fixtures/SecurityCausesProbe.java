import java.security.*;
import java.security.cert.*;
import java.security.spec.InvalidKeySpecException;

public class SecurityCausesProbe {
    public static void main(String[] args) {
        Exception cause = new Exception("original");
        Throwable[] errors = {
            new InvalidParameterException(cause), new DigestException(cause), new SignatureException("failed", cause),
            new InvalidKeyException(cause), new InvalidKeySpecException(cause),
            new KeyStoreException(cause), new KeyException("failed", cause),
            new ProviderException(cause), new CRLException(cause),
            new CertPathBuilderException(cause), new CertificateEncodingException(cause)
        };
        for (Throwable t : errors)
            System.out.println(t.getMessage() + " " + (t.getCause() == cause));
    }
}

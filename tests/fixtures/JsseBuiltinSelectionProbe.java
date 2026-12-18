import java.security.*;
import javax.net.ssl.*;

public class JsseBuiltinSelectionProbe {
    public static void main(String[] args) throws Exception {
        Provider p = Security.getProvider("SunJSSE");
        SSLContext base = SSLContext.getDefault();
        SSLContext context = SSLContext.getInstance("TLS", "SunJSSE");
        KeyManagerFactory keys = KeyManagerFactory.getInstance("SunX509", p);
        TrustManagerFactory trust = TrustManagerFactory.getInstance("PKIX", "SunJSSE");
        System.out.println(base == SSLContext.getDefault() && base.getProvider() == p);
        System.out.println(context.getProtocol() + "/" + keys.getAlgorithm() + "/" + trust.getAlgorithm());
        Security.removeProvider("SunJSSE");
        System.out.println(context.getProvider() == p && keys.getProvider() == p && trust.getProvider() == p);
        System.out.println(SSLContext.getInstance("TLS", p).getProvider() == p);
        System.out.println(KeyManagerFactory.getInstance("SunX509", p).getProvider() == p);
        System.out.println(TrustManagerFactory.getInstance("PKIX", p).getProvider() == p);
        try { KeyManagerFactory.getInstance("SunX509", "SunJSSE"); }
        catch (NoSuchProviderException e) { System.out.println(e.getMessage()); }
        try { SSLContext.getInstance("TLS"); }
        catch (NoSuchAlgorithmException e) { System.out.println(e.getMessage()); }
        try { TrustManagerFactory.getInstance("PKIX", (Provider)null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
    }
}

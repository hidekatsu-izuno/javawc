import java.security.*;
import java.util.Collections;
import javax.net.ssl.*;

public class JsseServicesProbe {
    public static final class Demo extends Provider {
        Demo() {
            super("DemoJSSE", 1.0, "deployment provider");
            register("SSLContext", "TLS", Context.class);
            register("KeyManagerFactory", "Keys", Keys.class);
            register("TrustManagerFactory", "Trust", Trust.class);
        }
        private void register(String type, String name, Class<?> impl) {
            putService(new Service(this, type, name, impl.getName(),
                    Collections.emptyList(), Collections.emptyMap()));
        }
    }
    public static final class Context extends SSLContextSpi {
        protected void engineInit(KeyManager[] k, TrustManager[] t, SecureRandom r) {
            System.out.println("context " + k.length + "/" + t.length);
        }
        protected SSLSocketFactory engineGetSocketFactory() { return null; }
        protected SSLServerSocketFactory engineGetServerSocketFactory() { return null; }
        protected SSLEngine engineCreateSSLEngine() { return null; }
        protected SSLEngine engineCreateSSLEngine(String host, int port) {
            System.out.println(host + "/" + port);
            return null;
        }
        protected SSLSessionContext engineGetClientSessionContext() { return null; }
        protected SSLSessionContext engineGetServerSessionContext() { return null; }
        protected SSLParameters engineGetDefaultSSLParameters() {
            return new SSLParameters(new String[]{"test"});
        }
        protected SSLParameters engineGetSupportedSSLParameters() {
            return new SSLParameters(new String[]{"one", "two"});
        }
    }
    public static final class Keys extends KeyManagerFactorySpi {
        int count;
        protected void engineInit(KeyStore ks, char[] pass) { count = pass.length; }
        protected void engineInit(ManagerFactoryParameters parameters) { count = 3; }
        protected KeyManager[] engineGetKeyManagers() { return new KeyManager[count]; }
    }
    public static final class Trust extends TrustManagerFactorySpi {
        int count;
        protected void engineInit(KeyStore ks) { count = 1; }
        protected void engineInit(ManagerFactoryParameters parameters) { count = 4; }
        protected TrustManager[] engineGetTrustManagers() { return new TrustManager[count]; }
    }
    static final class WrappedContext extends SSLContext {
        WrappedContext(Provider p) { super(new Context(), p, "wrapped"); }
    }
    static final class WrappedKeys extends KeyManagerFactory {
        WrappedKeys(Provider p) { super(new Keys(), p, "wrapped"); }
    }
    static final class WrappedTrust extends TrustManagerFactory {
        WrappedTrust(Provider p) { super(new Trust(), p, "wrapped"); }
    }
    static void check(Provider p, SSLContext c, KeyManagerFactory k, TrustManagerFactory t)
            throws Exception {
        System.out.println(c.getProtocol() + "/" + k.getAlgorithm() + "/" + t.getAlgorithm());
        System.out.println((c.getProvider() == p) + "/" + (k.getProvider() == p) + "/" + (t.getProvider() == p));
        k.init(null, new char[2]);
        t.init((KeyStore)null);
        c.init(k.getKeyManagers(), t.getTrustManagers(), null);
        k.init((ManagerFactoryParameters)null);
        t.init((ManagerFactoryParameters)null);
        c.init(k.getKeyManagers(), t.getTrustManagers(), null);
        System.out.println(c.createSSLEngine() == null && c.createSSLEngine("example.test", 443) == null
                && c.getSocketFactory() == null && c.getServerSocketFactory() == null
                && c.getClientSessionContext() == null && c.getServerSessionContext() == null);
        System.out.println(c.getDefaultSSLParameters().getCipherSuites()[0]
                + "/" + c.getSupportedSSLParameters().getCipherSuites().length);
    }
    public static void main(String[] args) throws Exception {
        Provider sun = Security.getProvider("SunJSSE");
        System.out.println(SSLContext.getInstance("TLS", sun).getProvider() == sun
                && KeyManagerFactory.getInstance("SunX509", "SunJSSE").getProvider() == sun
                && TrustManagerFactory.getInstance("PKIX", sun).getProvider() == sun);
        for (String name : new String[]{"missing", "", null, "SUN"}) {
            try { SSLContext.getInstance("TLS", name); }
            catch (Exception e) { System.out.println(e.getClass().getName() + "/" + e.getMessage()); }
        }
        try { KeyManagerFactory.getInstance("SunX509").init((ManagerFactoryParameters)null); }
        catch (InvalidAlgorithmParameterException e) { System.out.println("invalid parameters"); }
        Provider demo = new Demo();
        check(demo, new WrappedContext(demo), new WrappedKeys(demo), new WrappedTrust(demo));
        check(demo, SSLContext.getInstance("TLS", demo), KeyManagerFactory.getInstance("Keys", demo),
                TrustManagerFactory.getInstance("Trust", demo));
        Security.insertProviderAt(demo, 1);
        SSLContext c = SSLContext.getInstance("TLS");
        KeyManagerFactory k = KeyManagerFactory.getInstance("Keys");
        TrustManagerFactory t = TrustManagerFactory.getInstance("Trust", "DemoJSSE");
        Security.removeProvider("DemoJSSE");
        check(demo, c, k, t);
        System.out.println(SSLContext.getInstance("TLS").getProvider() == sun);
    }
}

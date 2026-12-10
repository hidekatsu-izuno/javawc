import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.security.Provider;
import java.security.Security;
import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.TrustManagerFactory;

public class JsseManagerProviderProbe {
    private static final String KEY = "ssl.KeyManagerFactory.algorithm";
    private static final String TRUST = "ssl.TrustManagerFactory.algorithm";

    public static void main(String[] args) throws Exception {
        KeyManagerFactory key = KeyManagerFactory.getInstance("sunx509");
        TrustManagerFactory trust = TrustManagerFactory.getInstance("PKIX");
        Provider provider = key.getProvider();
        System.out.println(provider.getName() + "|" + provider.getClass().getName()
                + "|" + provider.getVersion() + "|" + provider.getInfo());
        System.out.println("identity=" + (provider == key.getProvider()) + "|"
                + (provider == trust.getProvider()) + "|" + (provider == Security.getProvider("SunJSSE")));
        boolean listed = false;
        for (Provider installed : Security.getProviders()) {
            listed |= installed == provider;
        }
        System.out.println("registry=" + listed + "|" + (Security.getProvider("sunjsse") == null));
        printDefaults();
        Security.setProperty(KEY, "  NewSunX509  ");
        Security.setProperty(TRUST, "SunX509\t");
        printDefaults();
        Security.setProperty(KEY, "   ");
        printDefaults();

        for (String algorithm : new String[] {"sunx509", "PKIX", "NewSunX509", "missing", null}) {
            try {
                KeyManagerFactory factory = KeyManagerFactory.getInstance(algorithm);
                System.out.println("key=" + factory.getAlgorithm() + "|" + (factory.getProvider() == provider));
            } catch (Exception e) {
                System.out.println("key=" + e.getClass().getSimpleName() + "|" + e.getMessage());
            }
            try {
                TrustManagerFactory factory = TrustManagerFactory.getInstance(algorithm);
                System.out.println("trust=" + factory.getAlgorithm() + "|" + (factory.getProvider() == provider));
            } catch (Exception e) {
                System.out.println("trust=" + e.getClass().getSimpleName() + "|" + e.getMessage());
            }
        }

        declarations(KeyManagerFactory.class);
        declarations(TrustManagerFactory.class);
    }

    private static void printDefaults() {
        System.out.println("defaults=" + Security.getProperty(KEY) + "|" + KeyManagerFactory.getDefaultAlgorithm()
                + "|" + Security.getProperty(TRUST) + "|" + TrustManagerFactory.getDefaultAlgorithm());
    }

    private static void declarations(Class<?> type) throws Exception {
        Method open = type.getMethod("getInstance", String.class);
        Method provider = type.getMethod("getProvider");
        System.out.println(type.getSimpleName() + "=" + open.getExceptionTypes()[0].getName()
                + "|" + Modifier.isFinal(open.getModifiers()) + "|" + Modifier.isFinal(provider.getModifiers()));
    }
}

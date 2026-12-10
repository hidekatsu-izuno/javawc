import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.security.KeyStore;
import java.security.Provider;
import java.security.Security;

public class KeyStoreProviderProbe {
    @FunctionalInterface
    private interface Open {
        KeyStore apply() throws Exception;
    }

    public static void main(String[] args) throws Exception {
        String property = "keystore.type";
        printDefault(property);
        Security.setProperty(property, "\t PKCS12  ");
        printDefault(property);
        Security.setProperty(property, "  ");
        printDefault(property);

        for (String provider : new String[] {"SUN", "SunJSSE", "sun", "missing", "", null}) {
            inspect("named/" + provider, () -> KeyStore.getInstance("pKCs12", provider));
            inspect("unknown/" + provider, () -> KeyStore.getInstance("unknown", provider));
            inspect("null/" + provider, () -> KeyStore.getInstance(null, provider));
        }

        Provider sun = Security.getProvider("SUN");
        Provider jsse = Security.getProvider("SunJSSE");
        Provider custom = new Provider("SUN", 1.0, "Archive provider") {};
        for (Provider provider : new Provider[] {sun, jsse, custom, null}) {
            String name = provider == null ? null : provider.getName();
            inspect("supplied/" + name, () -> KeyStore.getInstance("pKCs12", provider));
            inspect("unknown/" + name, () -> KeyStore.getInstance("unknown", provider));
            inspect("null/" + name, () -> KeyStore.getInstance(null, provider));
        }

        for (String type : new String[] {"PKCS12", "PKC\u017f12", "P\u212aCS12", "unknown", "", null}) {
            inspect("preferred/" + type, () -> KeyStore.getInstance(type));
        }

        char[] password = "fixture".toCharArray();
        KeyStore store = KeyStore.getInstance("PKCS12", jsse);
        store.load(null, password);
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        store.store(output, password);
        KeyStore copy = KeyStore.getInstance("PKCS12", "SunJSSE");
        copy.load(new ByteArrayInputStream(output.toByteArray()), password);
        System.out.println("roundtrip=" + copy.size() + "|" + (copy.getProvider() == jsse));

        for (Class<?> type : new Class<?>[] {String.class, Provider.class}) {
            for (Class<?> exception : KeyStore.class.getMethod("getInstance", String.class, type)
                    .getExceptionTypes()) {
                System.out.println(type.getSimpleName() + " throws " + exception.getSimpleName());
            }
        }
    }

    private static void printDefault(String property) {
        System.out.println("default=" + KeyStore.getDefaultType() + "|" + Security.getProperty(property));
    }

    private static void inspect(String label, Open open) {
        try {
            KeyStore store = open.apply();
            Provider provider = store.getProvider();
            System.out.println(label + "=" + store.getType() + "|" + provider.getName() + "|"
                    + provider.getClass().getName() + "|" + (provider == Security.getProvider(provider.getName())));
        } catch (Exception e) {
            Throwable cause = e.getCause();
            String detail = cause == null ? "null" : cause.getClass().getSimpleName() + "|" + cause.getMessage();
            System.out.println(label + "=" + e.getClass().getSimpleName() + "|" + e.getMessage() + "|" + detail);
        }
    }
}

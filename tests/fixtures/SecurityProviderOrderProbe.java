import java.security.KeyStore;
import java.security.KeyStoreException;
import java.security.NoSuchProviderException;
import java.security.Provider;
import java.security.Security;

public class SecurityProviderOrderProbe {
    private static void show() {
        for (Provider p : Security.getProviders()) {
            String name = p.getName();
            if (name.equals("SUN") || name.equals("SunJSSE") || name.equals("SunJCE")
                    || name.equals("SunEC") || name.equals("SunRsaSign")) {
                System.out.println("provider=" + name);
            }
        }
        for (String type : new String[]{"JKS", "PKCS12"}) {
            try {
                System.out.println("preferred=" + KeyStore.getInstance(type).getProvider().getName());
            } catch (KeyStoreException e) {
                System.out.println(e.getClass().getName());
            }
            for (String name : new String[]{"SUN", "SunJSSE", "SunEC"}) {
                try {
                    System.out.println("explicit=" + KeyStore.getInstance(type, name).getProvider().getName());
                } catch (KeyStoreException | NoSuchProviderException e) {
                    System.out.println(e.getClass().getName());
                }
            }
        }
    }
    public static void main(String[] args) {
        for (int i = 1; i <= 5; i++) System.out.println(Security.getProperty("security.provider." + i));
        show();
        Security.setProperty("security.provider.1", "missing.Provider");
        System.out.println(Security.getProperty("security.provider.1"));
        show();
    }
}

import java.security.KeyStore;
import java.security.KeyStoreException;
import java.security.Provider;
import java.security.Security;

public class KeyStoreOrderProbe {
    static void show() throws Exception {
        for (String type : new String[]{"JKS", "CaseExactJKS", "DKS", "pkcs12"}) {
            System.out.print(type + ":");
            for (Provider p : Security.getProviders()) {
                Provider.Service service = p.getService("KeyStore", type);
                if (service != null) {
                    System.out.print(p.getName() + "=" + service.getAlgorithm() + "/" + service.getClassName() + " ");
                }
            }
            try {
                System.out.println("selected=" + KeyStore.getInstance(type).getProvider().getName());
            } catch (KeyStoreException unavailable) {
                System.out.println("unavailable");
            }
        }
    }
    public static void main(String[] args) throws Exception {
        show();
        Provider sun = Security.getProvider("SUN");
        Provider jsse = Security.getProvider("SunJSSE");
        Security.removeProvider("SunJSSE");
        Security.insertProviderAt(jsse, 1);
        show();
        Security.removeProvider("SUN");
        show();
        System.out.println("detached=" + (KeyStore.getInstance("JKS", sun).getProvider() == sun));
        Security.removeProvider("SunJSSE");
        show();
        Security.insertProviderAt(sun, 1);
        show();
    }
}

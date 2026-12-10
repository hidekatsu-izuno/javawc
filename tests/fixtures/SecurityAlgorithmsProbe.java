import java.security.Provider;
import java.security.SecureRandom;
import java.security.Security;
import java.util.Set;

public final class SecurityAlgorithmsProbe {
    private static void service(Provider provider, String type, String name) throws Exception {
        Provider.Service service = provider.getService(type, name);
        Object engine = service.newInstance(null);
        System.out.println(service.getType() + "|" + service.getAlgorithm() + "|"
                + service.getClassName() + "|" + service.getAttribute("ThreadSafe")
                + "|" + engine.getClass().getName());
    }

    public static void main(String[] args) throws Exception {
        Set<String> random = Security.getAlgorithms("seCurERaNdOm");
        System.out.println("random=" + random.contains("SHA1PRNG") + "|" + random.contains("NATIVEPRNG"));
        System.out.println("partial=" + Security.getAlgorithms("Secure").contains("ANDOM.SHA1PRNG"));
        Set<String> certificates = Security.getAlgorithms("CertificateFactory");
        System.out.println("certificates=" + certificates.contains("X.509") + "|" + certificates.contains("X509"));
        System.out.println("validation=" + Security.getAlgorithms("certpathvalidator").contains("PKIX"));
        for (String name : new String[] { null, "", "SecureRandom.", " SecureRandom", "UnknownEngine" }) {
            System.out.println("empty=" + Security.getAlgorithms(name).isEmpty());
        }
        try {
            random.add("Injected");
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable=true");
        }
        Provider sun = Security.getProvider("SUN");
        Provider[] providers = Security.getProviders();
        System.out.println("provider=" + (providers[0] == sun));
        providers[0] = null;
        System.out.println("snapshot=" + (Security.getProviders()[0] == sun));
        service(sun, "CertificateFactory", "X509");
        service(sun, "CertPathValidator", "PKIX");
        service(sun, "SecureRandom", "sha1prng");
        service(sun, "SecureRandom", "NativePRNG");
        SecureRandom left = SecureRandom.getInstance("SHA1PRNG", sun);
        SecureRandom right = SecureRandom.getInstance("SHA1PRNG", "SUN");
        left.setSeed(0x1726354998761234L);
        right.setSeed(0x1726354998761234L);
        System.out.println("sequence=" + (left.nextLong() == right.nextLong()));
    }
}

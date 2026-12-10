import java.security.Provider;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;

public final class SecurityProviderServiceProbe {
    private static final class Example extends Provider {
        Example() { super("Probe", 1, "example"); }
        void register(Service service) { putService(service); }
        void unregister(Service service) { removeService(service); }
    }

    public static void main(String[] args) {
        Example provider = new Example();
        List<String> aliases = new ArrayList<>(Arrays.asList("alias1", "alias2"));
        Map<String, String> attributes = new LinkedHashMap<>();
        attributes.put("Version", "first");
        attributes.put("version", "updated");
        Provider.Service service = new Provider.Service(provider, "messagedigest", "Demo", "implementation.Type", aliases, attributes);
        aliases.clear();
        attributes.clear();
        System.out.println((service.getProvider() == provider) + ":" + service.getType() + ":" +
                           service.getAlgorithm() + ":" + service.getClassName());
        System.out.println(service.getAttribute("VERSION") + ":" + service.getAttribute("missing"));
        System.out.print(service.toString());
        System.out.print(new Provider.Service(provider, "CustomEngine", "other", "class.name", null, null));
        try {
            service.getAttribute(null);
        } catch (NullPointerException expected) {
            System.out.println("null attribute");
        }
        try {
            new Provider.Service(null, "Signature", "test", "class.name", null, null);
        } catch (NullPointerException expected) {
            System.out.println("null provider");
        }

        Set<Provider.Service> before = provider.getServices();
        System.out.println(before == new Example().getServices());
        try {
            before.clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("unmodifiable empty services");
        }
        provider.register(service);
        Set<Provider.Service> after = provider.getServices();
        System.out.println(before.size() + ":" + after.size() + ":" + (after == provider.getServices()));
        System.out.println((service == provider.getService("MessageDigest", "demo")) + ":" +
                           (service == provider.getService("MessageDigest", "ALIAS1")) + ":" +
                           provider.getService("messagedigest", "Demo"));
        System.out.println(provider.getProperty("MessageDigest.Demo") + ":" +
                           provider.getProperty("Alg.Alias.MessageDigest.alias2") + ":" +
                           provider.getProperty("MessageDigest.Demo Version"));
        try {
            after.clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("unmodifiable services");
        }
        try {
            new Example().register(service);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            provider.getService(null, "demo");
        } catch (NullPointerException expected) {
            System.out.println("null type");
        }
        Provider.Service replacement = new Provider.Service(provider, "MessageDigest", "DEMO", "replacement.Type", null, null);
        provider.register(replacement);
        provider.unregister(service);
        System.out.println((replacement == provider.getService("MessageDigest", "Demo")) + ":" +
                           provider.getService("MessageDigest", "alias1") + ":" +
                           provider.getProperty("MessageDigest.Demo") + ":" +
                           provider.getProperty("MessageDigest.DEMO") + ":" + after.contains(service));
        provider.unregister(replacement);
        System.out.println(provider.getServices().size() + ":" + provider.getProperty("MessageDigest.DEMO"));
        provider.register(service);
        provider.clear();
        System.out.println(provider.getServices().size() + ":" + provider.getProperty("Provider.id name"));
    }
}

import java.security.Provider;

public final class SecurityProviderProbe {
    private static final class Example extends Provider {
        Example(String name, double version, String description) {
            super(name, version, description);
        }
    }

    public static void main(String[] args) {
        Example provider = new Example("JavaWC", 3.125, "example description");
        System.out.println(provider.getClass().getSuperclass().getName());
        System.out.println(Provider.class.getSuperclass().getName());
        System.out.println(provider.getName() + ":" + provider.getVersion() + ":" + provider.getInfo());
        showIdentity(provider);
        System.out.println(provider.put("Provider.id name", "invalid"));
        System.out.println(provider.putIfAbsent("Provider.other", "invalid"));
        System.out.println(provider.remove("Provider.id info", "example description"));
        System.out.println(provider.replace("Provider.id info", "invalid"));
        System.out.println(provider.remove("Provider.id info"));
        System.out.println(provider.put("probe", "value"));
        System.out.println(provider.getProperty("probe"));
        provider.clear();
        showIdentity(provider);
        showIdentity(new Example(null, -0.0, null));
    }

    private static void showIdentity(Provider provider) {
        System.out.println(provider + ":" + provider.size() + ":" + provider.getProperty("probe"));
        for (String field : new String[]{"name", "version", "info", "className"}) {
            System.out.println(provider.getProperty("Provider.id " + field));
        }
    }
}

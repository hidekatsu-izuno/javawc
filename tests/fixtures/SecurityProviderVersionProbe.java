import java.security.Provider;

public final class SecurityProviderVersionProbe extends Provider {
    private SecurityProviderVersionProbe(String version) {
        super("Versioned", version, "version probe");
    }

    public static void main(String[] args) {
        for (String version : new String[]{"25", "1.2.3-rc+16", "9.1-build", "7.4+5", "abc", "", null, ".5.6", "-1.25"}) {
            Provider provider = new SecurityProviderVersionProbe(version);
            System.out.println(provider + ":" + provider.getVersion() + ":" + provider.getVersionStr() + ":" +
                               provider.getProperty("Provider.id version") + ":" + provider.isConfigured());
        }
        try {
            new SecurityProviderVersionProbe("1.2").configure(null);
        } catch (UnsupportedOperationException expected) {
            System.out.println(expected.getMessage());
        }
    }
}

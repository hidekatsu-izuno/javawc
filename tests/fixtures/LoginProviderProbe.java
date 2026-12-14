import java.security.Provider;
import javax.security.auth.login.AppConfigurationEntry;
import javax.security.auth.login.Configuration;
import javax.security.auth.login.ConfigurationSpi;

@SuppressWarnings("deprecation")
public class LoginProviderProbe {
    public static class Params implements Configuration.Parameters {}

    public static class ProviderImpl extends Provider {
        public ProviderImpl() {
            super("LoginTest", 1.0, "Test provider");
            putService(new Service(this, "Configuration", "Test", ServiceImpl.class.getName(), null, null));
        }
    }

    public static class ServiceImpl extends ConfigurationSpi {
        public ServiceImpl(Configuration.Parameters parameters) {
            System.out.println(parameters instanceof Params);
        }

        protected AppConfigurationEntry[] engineGetAppConfigurationEntry(String name) {
            System.out.println(name);
            return new AppConfigurationEntry[0];
        }

        protected void engineRefresh() {
            System.out.println("refreshed");
        }
    }

    public static void main(String[] args) throws Exception {
        ProviderImpl provider = new ProviderImpl();
        Params params = new Params();
        Configuration cfg = Configuration.getInstance("Test", params, provider);
        System.out.println(cfg.getProvider() == provider);
        System.out.println(cfg.getType());
        System.out.println(cfg.getParameters() == params);
        System.out.println(cfg.getAppConfigurationEntry("foo").length);
        cfg.refresh();
    }
}

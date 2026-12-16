import jakarta.security.auth.message.config.*;
import jakarta.security.auth.message.module.ServerAuthModule;
import java.security.Security;
import java.util.Map;
import javax.security.auth.callback.CallbackHandler;

public class JakartaAuthFactoryProbe extends AuthConfigFactory {
    static class Provider implements AuthConfigProvider {
        public ClientAuthConfig getClientAuthConfig(String layer, String app, CallbackHandler h) {
            return null;
        }
        public ServerAuthConfig getServerAuthConfig(String layer, String app, CallbackHandler h) {
            return null;
        }
        public void refresh() {}
    }

    record Registration(String layer, String app, String description) implements RegistrationContext {
        public String getMessageLayer() { return layer; }
        public String getAppContext() { return app; }
        public String getDescription() { return description; }
        public boolean isPersistent() { return false; }
    }

    private AuthConfigProvider provider;
    private Registration registration;
    private RegistrationListener listener;

    public AuthConfigProvider getConfigProvider(String layer, String app, RegistrationListener listener) {
        this.listener = listener;
        return registration != null && registration.layer().equals(layer)
            && registration.app().equals(app) ? provider : null;
    }

    public String registerConfigProvider(AuthConfigProvider provider, String layer, String app, String description) {
        this.provider = provider;
        this.registration = new Registration(layer, app, description);
        return "one";
    }

    public String registerConfigProvider(String name, Map<String, String> properties, String layer,
                                         String app, String description) {
        throw new UnsupportedOperationException();
    }

    public boolean removeRegistration(String id) {
        if (registration == null || !"one".equals(id)) return false;
        if (listener != null) listener.notify(registration.layer(), registration.app());
        registration = null;
        provider = null;
        return true;
    }

    public String[] getRegistrationIDs(AuthConfigProvider p) {
        return registration != null && (p == null || p == provider) ? new String[]{"one"} : new String[0];
    }

    public RegistrationContext getRegistrationContext(String id) {
        return "one".equals(id) ? registration : null;
    }

    public String[] detachListener(RegistrationListener l, String layer, String app) {
        if (listener != l) return new String[0];
        listener = null;
        return new String[]{"one"};
    }

    public String registerServerAuthModule(ServerAuthModule module, Object context) {
        throw new UnsupportedOperationException();
    }
    public void removeServerAuthModule(Object context) { throw new UnsupportedOperationException(); }
    public void refresh() {}

    public static void main(String[] args) {
        String key = DEFAULT_FACTORY_SECURITY_PROPERTY;
        setFactory(null);
        System.out.println(getFactory() == null);
        var explicit = new JakartaAuthFactoryProbe();
        setFactory(explicit);
        Security.setProperty(key, "JakartaAuthFactoryProbe");
        System.out.println(getFactory() == explicit);
        setFactory(null);
        AuthConfigFactory factory = getFactory();
        System.out.println(factory != explicit && factory == getFactory());
        Provider provider = new Provider();
        String id = factory.registerConfigProvider(provider, "HttpServlet", "app", "example");
        RegistrationContext context = factory.getRegistrationContext(id);
        System.out.println(context.getDescription());
        System.out.println(context.isPersistent());
        System.out.println(factory.getRegistrationIDs(provider)[0]);
        RegistrationListener listener = (layer, app) -> System.out.println(layer + "/" + app);
        System.out.println(factory.getConfigProvider("HttpServlet", "app", listener) == provider);
        System.out.println(factory.removeRegistration(id));
        System.out.println(factory.getRegistrationContext(id) == null);
        Security.setProperty(key, "missing.example.Factory");
        setFactory(null);
        try {
            getFactory();
        } catch (SecurityException e) {
            System.out.println(e.getCause().getClass().getName());
        }
        Security.setProperty(key, "java.lang.String");
        try {
            getFactory();
        } catch (ClassCastException expected) {
            System.out.println("wrong type");
        }
        Security.setProperty(key, "JakartaAuthFactoryProbe");
        System.out.println(getFactory() instanceof JakartaAuthFactoryProbe);
    }
}

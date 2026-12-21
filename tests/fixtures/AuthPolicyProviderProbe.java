import java.security.*;
import javax.security.auth.Subject;
import javax.security.auth.callback.CallbackHandler;
import javax.security.auth.login.LoginException;

@SuppressWarnings("removal")
public class AuthPolicyProviderProbe {
    public static class ProviderImpl extends AuthProvider {
        private CallbackHandler expected;
        ProviderImpl() {
            super("PolicyProbe", "2.0", "application");
            putService(new Service(this, "Policy", "Probe", PolicyImpl.class.getName(), null, null));
        }
        public void setCallbackHandler(CallbackHandler handler) { expected = handler; }
        public void login(Subject subject, CallbackHandler handler) throws LoginException {
            if (handler != expected) throw new LoginException("unexpected callback");
            System.out.println("login");
        }
        public void logout() { System.out.println("logout"); }
    }

    public static class Params implements Policy.Parameters {}
    public static class PolicyImpl extends PolicySpi {
        private final Policy.Parameters parameters;
        private boolean refreshed;
        public PolicyImpl(Policy.Parameters parameters) { this.parameters = parameters; }
        protected boolean engineImplies(ProtectionDomain domain, Permission permission) {
            return parameters != null && !refreshed && permission.getName().equals("read");
        }
        protected void engineRefresh() { refreshed = true; }
        protected PermissionCollection engineGetPermissions(CodeSource source) {
            Permissions permissions = new Permissions();
            permissions.add(new RuntimePermission("query"));
            return permissions;
        }
    }

    public static void main(String[] args) throws Exception {
        AuthProvider provider = new ProviderImpl();
        CallbackHandler handler = callbacks -> {};
        provider.setCallbackHandler(handler);
        provider.login(null, handler);
        provider.logout();
        Params params = new Params();
        Policy policy = Policy.getInstance("Probe", params, provider);
        System.out.println(provider.getName() + ":" + provider.getVersionStr() + ":" + policy.getType());
        System.out.println((policy.getProvider() == provider) + ":" + (policy.getParameters() == params));
        System.out.println(policy.getPermissions((CodeSource)null).implies(new RuntimePermission("query")));
        System.out.println(policy.getPermissions((ProtectionDomain)null) == Policy.UNSUPPORTED_EMPTY_COLLECTION);
        RuntimePermission read = new RuntimePermission("read");
        System.out.println(policy.implies(null, read));
        policy.refresh();
        System.out.println(policy.implies(null, read));
        try {
            Policy.getInstance("unknown-probe", null);
            throw new AssertionError();
        } catch (NoSuchAlgorithmException expected) {
            System.out.println("absent");
        }
        try {
            Policy.getInstance("Probe", null, "unknown-provider");
            throw new AssertionError();
        } catch (NoSuchProviderException expected) {
            System.out.println("absent-provider");
        }
    }
}

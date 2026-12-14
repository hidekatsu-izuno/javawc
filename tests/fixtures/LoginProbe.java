import java.util.Collections;
import java.util.Map;
import javax.security.auth.PrivateCredentialPermission;
import javax.security.auth.Subject;
import javax.security.auth.callback.CallbackHandler;
import javax.security.auth.login.AppConfigurationEntry;
import javax.security.auth.login.AppConfigurationEntry.LoginModuleControlFlag;
import javax.security.auth.login.Configuration;
import javax.security.auth.login.FailedLoginException;
import javax.security.auth.login.LoginContext;
import javax.security.auth.login.LoginException;
import javax.security.auth.spi.LoginModule;

public class LoginProbe {
    public static class TestModule implements LoginModule {
        String role;
        public void initialize(Subject subject, CallbackHandler handler,
                               Map<String, ?> shared, Map<String, ?> options) {
            role = (String) options.get("role");
            System.out.println("init " + role + " " + (subject != null) + " " + shared.get("prior"));
            remember(shared, role);
        }
        @SuppressWarnings("unchecked")
        static void remember(Map<String, ?> shared, String value) {
            ((Map<String, Object>) shared).put("prior", value);
        }
        public boolean login() throws LoginException {
            System.out.println("login " + role);
            if (role.equals("fail")) throw new FailedLoginException("denied");
            return !role.equals("ignore");
        }
        public boolean commit() {
            System.out.println("commit " + role);
            return !role.equals("fail") && !role.equals("ignore");
        }
        public boolean abort() {
            System.out.println("abort " + role);
            return true;
        }
        public boolean logout() {
            System.out.println("logout " + role);
            return true;
        }
    }

    static final class Config extends Configuration {
        final AppConfigurationEntry[] entries;
        Config(AppConfigurationEntry... entries) { this.entries = entries; }
        public AppConfigurationEntry[] getAppConfigurationEntry(String name) {
            return name.equals("other") ? entries : null;
        }
    }

    static AppConfigurationEntry entry(LoginModuleControlFlag flag, String role) {
        return new AppConfigurationEntry(TestModule.class.getName(), flag, Collections.singletonMap("role", role));
    }

    static PrivateCredentialPermission rule(String name) {
        return new PrivateCredentialPermission(name, "rEAd");
    }
    static void permissions() {
        PrivateCredentialPermission p = rule("Secret User \"John Doe\" Group \"staff\"");
        PrivateCredentialPermission q = rule("Secret Group \"staff\" User \"John Doe\"");
        System.out.println(p.getName());
        System.out.println(p.getActions());
        System.out.println(p.getCredentialClass());
        System.out.println(p.equals(q) + " " + (p.hashCode() == "Secret".hashCode()));
        System.out.println(p.newPermissionCollection() == null);
        System.out.println(p.implies(null));
        String[][] principals = p.getPrincipals();
        principals[0][0] = null;
        for (String[] pair : p.getPrincipals()) System.out.println(pair[0] + "=" + pair[1]);
        for (String spec : new String[]{"* * \"*\"", "Secret Group \"*\"", "Secret User \"Doe\"",
                                         "Secret User \"John Doe\"", "Token * \"*\""}) {
            System.out.println(rule(spec).implies(p) + " " + p.implies(rule(spec)));
        }
        for (String invalid : new String[]{"", "Secret", "Secret User", "Secret * \"staff\"", "Secret User bad"}) {
            try {
                rule(invalid);
                throw new AssertionError(invalid);
            } catch (IllegalArgumentException expected) {
                System.out.println("bad");
            }
        }
    }

    public static void main(String[] args) throws Exception {
        permissions();
        AppConfigurationEntry ok = entry(LoginModuleControlFlag.REQUIRED, "ok");
        AppConfigurationEntry fast = entry(LoginModuleControlFlag.SUFFICIENT, "fast");
        AppConfigurationEntry ignored = entry(LoginModuleControlFlag.OPTIONAL, "ignore");
        AppConfigurationEntry error = entry(LoginModuleControlFlag.REQUISITE, "fail");
        System.out.println(ok.getControlFlag());
        System.out.println(ok.getLoginModuleName());
        try {
            ok.getOptions().clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("read-only");
        }
        Configuration initial = Configuration.getConfiguration();
        Config config = new Config(ignored, fast, ok);
        Configuration.setConfiguration(config);
        System.out.println(Configuration.getConfiguration() == config);
        LoginContext context = new LoginContext("example");
        Configuration.setConfiguration(initial);
        System.out.println(context.getSubject() == null);
        context.login();
        System.out.println(context.getSubject() != null);
        context.logout();
        System.out.println(context.getSubject() != null);
        Subject supplied = new Subject();
        LoginContext fail = new LoginContext("app", supplied, null, new Config(error, ok));
        try {
            fail.login();
        } catch (FailedLoginException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(fail.getSubject() == supplied);
        try {
            new LoginContext("app", null, null, new Config(ignored)).login();
        } catch (LoginException expected) {
            System.out.println(expected.getMessage());
        }
        Configuration file = Configuration.getInstance("JavaLoginConfig", null);
        System.out.println(file.getProvider().getName() + " " + file.getType());
        try {
            Configuration.getInstance("missing", null);
        } catch (java.security.NoSuchAlgorithmException expected) {
            System.out.println("missing provider algorithm");
        }
    }
}

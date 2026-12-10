import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.net.URI;
import java.security.DomainLoadStoreParameter;
import java.security.KeyStore;
import java.security.Security;
import java.security.spec.AlgorithmParameterSpec;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;
import javax.security.auth.Destroyable;

public class DomainKeyStoreProbe {
    public static void main(String[] args) throws Exception {
        char[] password = "changeit".toCharArray();
        KeyStore.PasswordProtection protection = new KeyStore.PasswordProtection(password);
        password[0] = 'x';
        System.out.println("password copy=" + (protection.getPassword()[0] == 'c')
                + "|" + (protection.getPassword() == protection.getPassword()));
        AlgorithmParameterSpec settings = new AlgorithmParameterSpec() {};
        KeyStore.PasswordProtection named = new KeyStore.PasswordProtection(null, "probe", settings);
        System.out.println("password metadata=" + named.getProtectionAlgorithm() + "|"
                + (named.getProtectionParameters() == settings) + "|" + (named.getPassword() == null));
        Destroyable unsupported = new Destroyable() {};
        try {
            unsupported.destroy();
        } catch (Exception e) {
            System.out.println("destroy default=" + e.getClass().getSimpleName() + "|" + unsupported.isDestroyed());
        }

        KeyStore domain = KeyStore.getInstance("dKs", "SUN");
        System.out.println("factory=" + domain.getType() + "|" + (domain.getProvider() == Security.getProvider("SUN")));
        try {
            domain.load((KeyStore.LoadStoreParameter) null);
        } catch (UnsupportedOperationException e) {
            System.out.println("missing parameter=" + e.getMessage());
        }

        Map<String, KeyStore.ProtectionParameter> passwords = new HashMap<>();
        passwords.put("Alpha", protection);
        domain.load(new DomainLoadStoreParameter(URI.create(args[0] + "#sELected"), passwords));
        ArrayList<String> aliases = Collections.list(domain.aliases());
        Collections.sort(aliases);
        System.out.println("members=" + domain.size() + "|" + aliases);
        System.out.println("lookup=" + domain.containsAlias("FIRST") + "|" + domain.containsAlias("Alpha::FIRST")
                + "|" + domain.containsAlias("alpha::first") + "|" + domain.containsAlias("Missing::first"));
        char[] correct = "changeit".toCharArray();
        System.out.println("key=" + domain.getKey("Alpha::first", correct).getAlgorithm()
                + "|" + domain.getCertificateChain("first").length + "|" + domain.isKeyEntry("first"));
        System.out.println("certificate=" + domain.getCertificate("Beta::second").getType());
        try {
            domain.store(new ByteArrayOutputStream(), correct);
        } catch (UnsupportedOperationException e) {
            System.out.println("stream store=" + e.getMessage());
        }
        domain.deleteEntry("Alpha::FIRST");
        System.out.println("write=" + domain.size() + "|" + domain.containsAlias("first") + "|" + domain.containsAlias("second"));

        try {
            domain.load(new DomainLoadStoreParameter(URI.create(args[0] + "#Absent"), passwords));
        } catch (IOException e) {
            System.out.println("missing domain=" + e.getMessage().startsWith("Error locating domain configuration data for: ")
                    + "|" + domain.size());
        }
        char[] shared = protection.getPassword();
        protection.destroy();
        try {
            protection.getPassword();
        } catch (IllegalStateException e) {
            System.out.println("destroyed=" + protection.isDestroyed() + "|" + (shared[0] == ' ') + "|" + e.getMessage());
        }
    }
}

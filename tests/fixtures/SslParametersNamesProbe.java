import java.net.http.HttpClient;
import java.security.AlgorithmConstraints;
import java.security.AlgorithmParameters;
import java.security.Key;
import java.util.Arrays;
import java.util.Set;
import javax.net.ssl.*;

public class SslParametersNamesProbe {
    @SuppressWarnings("rawtypes")
    static class Rules implements AlgorithmConstraints {
        public boolean permits(Set p, String s, AlgorithmParameters a) { return true; }
        public boolean permits(Set p, Key k) { return true; }
        public boolean permits(Set p, String s, Key k, AlgorithmParameters a) { return true; }
    }

    static void print(SSLParameters p, AlgorithmConstraints rules) {
        System.out.println(p.getAlgorithmConstraints() == rules);
        System.out.println(Arrays.toString(p.getSignatureSchemes()));
        System.out.println(Arrays.toString(p.getNamedGroups()));
    }

    public static void main(String[] args) throws Exception {
        SSLParameters p = new SSLParameters();
        print(p, null);
        AlgorithmConstraints rules = new Rules();
        p.setAlgorithmConstraints(rules);
        String[] schemes = {"rsa_pss_rsae_sha256", "rsa_pss_rsae_sha256"};
        String[] groups = {"x25519", "secp256r1"};
        p.setSignatureSchemes(schemes);
        p.setNamedGroups(groups);
        schemes[0] = groups[0] = "modified";
        p.getSignatureSchemes()[1] = "modified";
        p.getNamedGroups()[1] = "modified";
        try { p.setNamedGroups(new String[]{"x25519", "x25519"}); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        try { p.setNamedGroups(new String[]{null}); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        try { p.setSignatureSchemes(new String[]{" \t"}); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        print(p, rules);

        SSLContext context = SSLContext.getDefault();
        SSLEngine engine = context.createSSLEngine();
        engine.setSSLParameters(p);
        try (SSLSocket socket = (SSLSocket)context.getSocketFactory().createSocket();
             SSLServerSocket server = (SSLServerSocket)context.getServerSocketFactory().createServerSocket();
             HttpClient client = HttpClient.newBuilder().sslParameters(p).build()) {
            socket.setSSLParameters(p);
            server.setSSLParameters(p);
            p.setSignatureSchemes(new String[0]);
            p.setNamedGroups(new String[0]);
            print(p, rules);
            p.setAlgorithmConstraints(null);
            p.setSignatureSchemes(null);
            p.setNamedGroups(null);
            print(p, null);
            print(engine.getSSLParameters(), rules);
            print(socket.getSSLParameters(), rules);
            print(server.getSSLParameters(), rules);
            print(client.sslParameters(), rules);
        }
    }
}

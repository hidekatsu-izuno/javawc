import java.io.IOException;
import java.io.InputStream;
import java.net.Socket;
import java.net.URI;
import java.security.cert.CertificateException;
import java.security.cert.CertificateFactory;
import java.security.cert.X509Certificate;
import java.net.http.*;
import java.time.Duration;
import java.util.concurrent.ExecutionException;
import javax.net.ssl.*;

public class HttpTlsConstraintsProbe {
    static final String TLS12 = SslConstraintsProbe.TLS12;
    static final String TLS13 = SslConstraintsProbe.TLS13;
    static final String AES12 = SslConstraintsProbe.AES12;
    static final String AES13 = SslConstraintsProbe.AES13;

    static HttpResponse<String> send(HttpClient client, String url, boolean async) throws Exception {
        HttpRequest request = HttpRequest.newBuilder(URI.create(url)).timeout(Duration.ofSeconds(8)).build();
        HttpResponse.BodyHandler<String> handler = HttpResponse.BodyHandlers.ofString();
        try {
            return async ? client.sendAsync(request, handler).get() : client.send(request, handler);
        } catch (ExecutionException e) {
            if (e.getCause() instanceof SSLHandshakeException) throw (SSLHandshakeException)e.getCause();
            throw e;
        }
    }

    static void exercise(String origin, boolean async, boolean fallback, String denied) throws Exception {
        SslConstraintsProbe.Rules rules = new SslConstraintsProbe.Rules();
        SSLParameters parameters = new SSLParameters();
        parameters.setProtocols(fallback ? new String[]{TLS13, TLS12} : new String[]{TLS12});
        parameters.setCipherSuites(fallback ? new String[]{AES13, AES12} : new String[]{AES12});
        parameters.setAlgorithmConstraints(rules);
        // A previous scenario may have seeded a resumable TLS 1.2 session.
        // A signature constraint must be tested on a full handshake.
        HttpClient.Builder builder = HttpClient.newBuilder();
        if (denied.equals("RSA")) {
            SSLContext isolated = SSLContext.getInstance("TLS");
            isolated.init(null, null, null);
            builder.sslContext(isolated);
            rules.usage = java.security.CryptoPrimitive.SIGNATURE;
        }
        HttpClient client = builder.sslParameters(parameters)
                .version(HttpClient.Version.HTTP_1_1).build();
        rules.denied = denied;
        try {
            HttpResponse<String> response = send(client, origin + "/first", async);
            if (!fallback) throw new AssertionError("handshake should have rejected " + denied);
            SSLSession tls = response.sslSession().orElseThrow();
            System.out.println(denied + " " + response.statusCode() + " " + tls.getProtocol() + " "
                    + tls.getCipherSuite());
            String connection = response.headers().firstValue("X-Connection").orElseThrow();
            rules.checked = false;
            HttpResponse<String> pooled = send(client, origin + "/close", !async);
            System.out.println("reuse " + connection.equals(pooled.headers().firstValue("X-Connection").orElseThrow())
                    + " checked " + rules.checked);
            // The server closed this connection. A fresh TLS negotiation must read the
            // current policy even though the client and its SSLContext are unchanged.
            rules.denied = TLS12;
            HttpResponse<String> fresh = send(client, origin + "/close", async);
            System.out.println("new " + fresh.sslSession().orElseThrow().getProtocol() + " checked " + rules.checked);
        } catch (IOException failure) {
            if (fallback || !rules.checked) throw failure;
            if (!(failure instanceof SSLHandshakeException) &&
                    !(failure.getCause() instanceof SSLHandshakeException)) throw failure;
            System.out.println(denied + " rejected " + failure.getClass().getSimpleName()
                    + " " + (failure.getCause() instanceof SSLHandshakeException));
        }
        if (client.sslParameters().getProtocols().length != (fallback ? 2 : 1))
            throw new AssertionError("modified public settings");
    }

    static final class Pin extends X509ExtendedTrustManager {
        final X509Certificate expected;
        final SslConstraintsProbe.Rules rules;
        boolean verified;

        Pin(SslConstraintsProbe.Rules rules) throws Exception {
            this.rules = rules;
            try (InputStream in = HttpTlsConstraintsProbe.class.getResourceAsStream("/cert.pem")) {
                expected = (X509Certificate)CertificateFactory.getInstance("X.509").generateCertificate(in);
            }
        }

        public void checkServerTrusted(X509Certificate[] chain, String auth, SSLEngine engine)
                throws CertificateException {
            if (!rules.checked || engine.getSSLParameters().getAlgorithmConstraints() != rules)
                throw new CertificateException("missing engine constraints");
            if (chain.length == 0 || !expected.equals(chain[0]))
                throw new CertificateException("unexpected server certificate");
            verified = true;
        }
        public X509Certificate[] getAcceptedIssuers() { return new X509Certificate[]{expected}; }
        public void checkServerTrusted(X509Certificate[] c, String a) { throw new AssertionError(); }
        public void checkServerTrusted(X509Certificate[] c, String a, Socket s) { throw new AssertionError(); }
        public void checkClientTrusted(X509Certificate[] c, String a) { throw new AssertionError(); }
        public void checkClientTrusted(X509Certificate[] c, String a, Socket s) { throw new AssertionError(); }
        public void checkClientTrusted(X509Certificate[] c, String a, SSLEngine e) { throw new AssertionError(); }
    }

    static void withTrustManager(String origin, boolean async, String denied) throws Exception {
        SslConstraintsProbe.Rules rules = new SslConstraintsProbe.Rules();
        rules.denied = denied;
        Pin trust = new Pin(rules);
        SSLContext context = SSLContext.getInstance("TLS");
        context.init(null, new TrustManager[]{trust}, null);
        SSLParameters p = new SSLParameters();
        p.setAlgorithmConstraints(rules);
        HttpClient client = HttpClient.newBuilder().sslContext(context).sslParameters(p)
                .version(HttpClient.Version.HTTP_1_1).build();
        HttpResponse<String> response = send(client, origin + "/close", async);
        System.out.println("trust " + trust.verified + " " + response.sslSession().orElseThrow().getProtocol());
    }

    static void finiteField(String origin, boolean async, String policy) throws Exception {
        SslConstraintsProbe.Rules rules = new SslConstraintsProbe.Rules();
        rules.denied = policy;
        SSLParameters parameters = new SSLParameters();
        parameters.setProtocols(new String[]{TLS12});
        parameters.setCipherSuites(new String[]{SslConstraintsProbe.DHE12});
        parameters.setAlgorithmConstraints(rules);
        SSLContext context = SSLContext.getInstance("TLS");
        context.init(null, null, null);
        HttpClient client = HttpClient.newBuilder().sslContext(context).sslParameters(parameters)
                .version(HttpClient.Version.HTTP_1_1).build();
        try {
            HttpResponse<String> response = send(client, origin + "/close", async);
            if (!policy.equals("params-dh")) throw new AssertionError("accepted forbidden group");
            System.out.println(policy + " " + response.sslSession().orElseThrow().getCipherSuite());
        } catch (IOException e) {
            if (!rules.checked || policy.equals("params-dh")) throw e;
            System.out.println(policy + " rejected");
        }
    }

    static void certificate(String origin, boolean async, String source, String policy) throws Exception {
        SslCertificateConstraintsProbe rules = new SslCertificateConstraintsProbe();
        rules.source = source;
        SSLParameters parameters = new SSLParameters();
        parameters.setProtocols(new String[]{TLS12});
        parameters.setCipherSuites(new String[]{AES12});
        parameters.setAlgorithmConstraints(rules);
        HttpClient client = HttpClient.newBuilder().sslContext(rules.context(policy)).sslParameters(parameters)
                .version(HttpClient.Version.HTTP_1_1).build();
        try {
            HttpResponse<String> response = send(client, origin + "/close", async);
            if (!policy.equals("allow") || response.statusCode() != 200)
                throw new AssertionError("unexpected certificate acceptance");
        } catch (IOException e) {
            if (policy.equals("allow") || rules.keys == 0) throw e;
        }
        // HttpClient can retry an exchange. The engine probe compares exact
        // callback counts for one handshake; here check usage on every attempt.
        if (rules.signatures == 0 || rules.signatures != rules.keys)
            throw new AssertionError("missing certificate key usages");
        System.out.println("certificate " + source + "/" + policy + " checked");
    }

    static void peerKey(String origin, boolean async, String suite, boolean reject) throws Exception {
        SslConstraintsProbe.Rules rules = new SslConstraintsProbe.Rules();
        rules.quiet = true;
        rules.denied = (reject ? "ephemeral-deny" : "ephemeral")
                + (suite.equals(AES13) ? "-13" : suite.equals(AES12) ? "-ec" : "-dh");
        SSLParameters parameters = new SSLParameters();
        parameters.setProtocols(new String[]{suite.equals(AES13) ? TLS13 : TLS12});
        parameters.setCipherSuites(new String[]{suite});
        parameters.setAlgorithmConstraints(rules);
        SSLContext context = SSLContext.getInstance("TLS");
        context.init(null, null, null);
        HttpClient client = HttpClient.newBuilder().sslContext(context).sslParameters(parameters)
                .version(HttpClient.Version.HTTP_1_1).build();
        try {
            HttpResponse<String> response = send(client, origin + (reject ? "/forbidden-peer-key" : "/close"), async);
            if (reject || response.statusCode() != 200) throw new AssertionError("unexpected response");
        } catch (IOException e) {
            if (!reject) throw e;
        }
        if (!rules.checked) throw new AssertionError("missing peer key " + suite);
        System.out.println("peer " + async + " " + rules.denied);
        if (reject) {
            // A rejected full handshake must not seed a pooled connection or
            // a TLS 1.2 resumable session that bypasses the next key check.
            rules.checked = false;
            rules.denied = rules.denied.replace("-deny", "");
            HttpResponse<String> fresh = send(client, origin + "/close", !async);
            if (!rules.checked || fresh.statusCode() != 200)
                throw new AssertionError("reused rejected connection " + suite);
            System.out.println("rechecked " + suite);
        }
    }

    public static void main(String[] args) throws Exception {
        String origin = "https://127.0.0.1:" + args[0];
        for (boolean async : new boolean[]{false, true}) {
            for (String source : new String[]{"store", "supplied", "platform", "freshDefault"}) {
                certificate(origin, async, source, "allow");
                certificate(origin, async, source, "subject");
            }
            for (String suite : new String[]{AES12, AES13, SslConstraintsProbe.DHE12}) {
                peerKey(origin, async, suite, false);
                peerKey(origin, async, suite, true);
            }
            finiteField(origin, async, "params-dh");
            finiteField(origin, async, "deny-dh");
            finiteField(origin, async, "deny-small-dh");
            exercise(origin, async, false, TLS12);
            exercise(origin, async, false, AES12);
            exercise(origin, async, false, "RSA");
            exercise(origin, async, true, TLS13);
            exercise(origin, async, true, AES13);
            withTrustManager(origin, async, TLS13);
            withTrustManager(origin, async, "deny-p256");
            withTrustManager(origin, async, "deny-pss256");
        }
    }
}

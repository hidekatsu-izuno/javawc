import java.io.InputStream;
import java.nio.ByteBuffer;
import java.security.*;
import java.security.spec.PSSParameterSpec;
import java.security.spec.MGF1ParameterSpec;
import java.security.cert.CertificateFactory;
import java.util.Set;
import java.util.Arrays;
import java.security.cert.CertStore;
import java.security.cert.CollectionCertStoreParameters;
import java.security.cert.PKIXBuilderParameters;
import java.security.cert.X509CertSelector;
import java.util.Collections;
import javax.net.ssl.*;

public class SslCertificateConstraintsProbe implements AlgorithmConstraints {
    String deny;
    String source = "store";
    int signatures, keys, issuers;
    boolean sawAllowedIssuer, sawEcIssuer;

    static void checkSignature(String resource, String algorithm) throws Exception {
        try (InputStream in = SslCertificateConstraintsProbe.class.getResourceAsStream(resource)) {
            java.security.cert.X509Certificate cert = (java.security.cert.X509Certificate)
                    CertificateFactory.getInstance("X.509").generateCertificate(in);
            if (!algorithm.equalsIgnoreCase(cert.getSigAlgName()) || cert.getSigAlgParams() != null)
                throw new AssertionError(resource);
        }
    }

    static void checkParameters(String name, AlgorithmParameters params) {
        if (params != null && (name.equalsIgnoreCase("SHA256withRSA")
                || name.equalsIgnoreCase("SHA256withECDSA")))
            throw new AssertionError(name + " unexpected parameters");
    }

    public boolean permits(Set<CryptoPrimitive> ops, String name, AlgorithmParameters params) {
        checkParameters(name, params);
        if (name.equalsIgnoreCase("RSASSA-PSS") && params != null) {
            try {
                PSSParameterSpec spec = params.getParameterSpec(PSSParameterSpec.class);
                if (spec.getSaltLength() == 24) System.out.println("signature/" + spec.getDigestAlgorithm());
            } catch (Exception e) { throw new AssertionError(e); }
        }
        return true;
    }
    public boolean permits(Set<CryptoPrimitive> ops, Key key) {
        if (!key.getAlgorithm().equals("RSA")) return true;
        if (ops.contains(CryptoPrimitive.SIGNATURE)) signatures++;
        if (ops.contains(CryptoPrimitive.KEY_ENCAPSULATION)) keys++;
        return !(deny.equals("subject") && ops.contains(CryptoPrimitive.KEY_ENCAPSULATION))
                && !(deny.equals("intermediate") && !ops.contains(CryptoPrimitive.KEY_ENCAPSULATION));
    }
    public boolean permits(Set<CryptoPrimitive> ops, String name, Key key, AlgorithmParameters params) {
        checkParameters(name, params);
        if (source.equals("ecdsa") && name.equalsIgnoreCase("SHA256withECDSA")
                && ops.contains(CryptoPrimitive.SIGNATURE) && "EC".equals(key.getAlgorithm())) {
            sawEcIssuer = true;
            return !deny.equals("ecIssuer");
        }
        if (source.equals("alternative") && (name.equalsIgnoreCase("SHA384withRSA")
                || name.equalsIgnoreCase("SHA512withRSA"))) {
            if (deny.equals("both") || name.equalsIgnoreCase(deny)) return false;
            sawAllowedIssuer = true;
        }
        if (name.equalsIgnoreCase("SHA256withRSA") && key.getAlgorithm().equals("RSA")
                && ops.contains(CryptoPrimitive.SIGNATURE)) issuers++;
        if (name.equalsIgnoreCase("RSASSA-PSS")) {
            try {
                PSSParameterSpec spec = params.getParameterSpec(PSSParameterSpec.class);
                MGF1ParameterSpec mgf = (MGF1ParameterSpec) spec.getMGFParameters();
                byte[] encoded = params.getEncoded();
                encoded[0] = 0;
                if (params.getEncoded()[0] != 48) throw new AssertionError("shared DER");
                System.out.println(params.getAlgorithm() + "/" + spec.getDigestAlgorithm()
                    + "/" + mgf.getDigestAlgorithm() + "/" + spec.getSaltLength()
                    + "/" + spec.getTrailerField() + "/" + Arrays.hashCode(params.getEncoded()));
                return !(deny.equals("salt") && spec.getSaltLength() == 24);
            } catch (Exception e) { throw new AssertionError(e); }
        }
        return !deny.equals("issuer");
    }

    SSLContext context(String policy) throws Exception {
        deny = policy;
        if (source.equals("default")) return SSLContext.getDefault();
        if (source.equals("freshDefault")) return SSLContext.getInstance("Default");
        if (source.equals("platform") || source.equals("empty")) {
            SSLContext platform = SSLContext.getInstance("TLS");
            platform.init(null, source.equals("empty") ? new TrustManager[0] : null, null);
            return platform;
        }
        KeyStore anchors = KeyStore.getInstance("PKCS12");
        anchors.load(null, null);
        try (InputStream input = getClass().getResourceAsStream("/ca.pem")) {
            anchors.setCertificateEntry("root", CertificateFactory.getInstance("X.509").generateCertificate(input));
        }
        TrustManagerFactory trust = TrustManagerFactory.getInstance("PKIX");
        if (source.equals("store") || source.equals("pss") || source.equals("ecdsa")) {
            trust.init(anchors);
        } else {
            PKIXBuilderParameters params = new PKIXBuilderParameters(anchors, new X509CertSelector());
            params.setRevocationEnabled(false);
            if (source.equals("builder")) {
                try (InputStream input = getClass().getResourceAsStream("/intermediate.pem")) {
                    java.security.cert.Certificate issuer = CertificateFactory.getInstance("X.509").generateCertificate(input);
                    params.addCertStore(CertStore.getInstance("Collection",
                            new CollectionCertStoreParameters(Collections.singletonList(issuer))));
                }
            }
            if (source.equals("alternative")) {
                for (String path : new String[]{"/ca384.pem", "/ca512.pem"}) {
                    try (InputStream input = getClass().getResourceAsStream(path)) {
                        java.security.cert.Certificate issuer = CertificateFactory.getInstance("X.509").generateCertificate(input);
                        params.addCertStore(CertStore.getInstance("Collection",
                                new CollectionCertStoreParameters(Collections.singletonList(issuer))));
                    }
                }
            }
            trust.init(new CertPathTrustManagerParameters(params));
        }
        SSLContext context = SSLContext.getInstance("TLS");
        context.init(null, trust.getTrustManagers(), null);
        return context;
    }

    void run(String mode, String policy) throws Exception {
        source = mode;
        // The shared default context must not resume an earlier policy's session.
        int port = 443 + Arrays.asList("allow", "subject", "issuer", "intermediate").indexOf(policy);
        SSLEngine client = context(policy).createSSLEngine("localhost", port);
        String identity = source.equals("ecdsa") ? "/ecdsa.p12"
                : source.startsWith("pss") ? "/pss.p12"
                : (source.equals("builder") || source.equals("alternative")) ? "/leaf.p12" : "/cipher-order.p12";
        SSLEngine server = SslEnginePair.context(identity).createSSLEngine();
        client.setUseClientMode(true);
        server.setUseClientMode(false);
        for (SSLEngine engine : new SSLEngine[]{client, server}) {
            engine.setEnabledProtocols(new String[]{"TLSv1.2"});
            engine.setEnabledCipherSuites(new String[]{"TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256"});
        }
        SSLParameters p = client.getSSLParameters();
        p.setAlgorithmConstraints(this);
        client.setSSLParameters(p);
        ByteBuffer toClient = ByteBuffer.allocate(65536);
        ByteBuffer toServer = ByteBuffer.allocate(65536);
        ByteBuffer data = ByteBuffer.allocate(65536);
        toClient.flip();
        toServer.flip();
        boolean accepted = false;
        try {
            client.beginHandshake();
            server.beginHandshake();
            for (int i = 0; i < 100; i++) {
                boolean progress = SslEnginePair.step(client, toClient, toServer, data)
                        | SslEnginePair.step(server, toServer, toClient, data);
                if (client.getHandshakeStatus() == SSLEngineResult.HandshakeStatus.NOT_HANDSHAKING
                        && server.getHandshakeStatus() == SSLEngineResult.HandshakeStatus.NOT_HANDSHAKING) {
                    accepted = true;
                    break;
                }
                if (!progress) throw new AssertionError("stalled handshake");
            }
        } catch (SSLException expected) {
            if (policy.equals("allow") || (source.equals("alternative") && !policy.equals("both"))) throw expected;
        }
        if (source.equals("alternative")) {
            if (accepted == policy.equals("both") || accepted != sawAllowedIssuer)
                throw new AssertionError(source + "/" + policy + "/" + accepted);
            System.out.println(source + "/" + policy + "/" + accepted);
            return;
        }
        if (source.equals("ecdsa") && !sawEcIssuer) throw new AssertionError("missing EC callback");
        if (accepted != policy.equals("allow")) throw new AssertionError(source + "/" + policy);
        // PKIX can retry a failed build with additional stores. Compare
        // the decisions and callbacks reached independently of retries.
        if (source.equals("builder") && !accepted) {
            System.out.println(source + "/" + policy + "/" + accepted + "/" + (signatures > 0)
                    + "/" + (keys > 0) + "/" + (issuers > 0));
        } else {
            System.out.println(source + "/" + policy + "/" + accepted + "/" + signatures + "/" + keys + "/" + issuers);
        }
    }

    public static void main(String[] args) throws Exception {
        checkSignature("/intermediate.pem", "SHA256withRSA");
        checkSignature("/ecdsa.pem", "SHA256withECDSA");
        new SslCertificateConstraintsProbe().run("ecdsa", "allow");
        new SslCertificateConstraintsProbe().run("ecdsa", "ecIssuer");
        for (String policy : new String[]{"SHA384withRSA", "SHA512withRSA", "both"})
            new SslCertificateConstraintsProbe().run("alternative", policy);
        new SslCertificateConstraintsProbe().run("pss", "allow");
        new SslCertificateConstraintsProbe().run("pss", "salt");
        new SslCertificateConstraintsProbe().run("pss-supplied", "allow");
        new SslCertificateConstraintsProbe().run("pss-supplied", "salt");
        new SslCertificateConstraintsProbe().run("empty", "reject");
        for (String mode : new String[]{"store", "supplied", "builder", "platform", "default"}) {
            for (String policy : new String[]{"allow", "subject", "issuer", "intermediate"})
                new SslCertificateConstraintsProbe().run(mode, policy);
        }
    }
}

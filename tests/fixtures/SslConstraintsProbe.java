import java.nio.ByteBuffer;
import java.security.AlgorithmConstraints;
import java.security.AlgorithmParameters;
import java.security.CryptoPrimitive;
import java.security.Key;
import java.security.spec.*;
import java.util.Set;
import javax.net.ssl.*;

public class SslConstraintsProbe {
    static final String TLS12 = "TLSv1.2";
    static final String TLS13 = "TLSv1.3";
    static final String AES12 = "TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256";
    static final String DHE12 = "TLS_DHE_RSA_WITH_AES_128_GCM_SHA256";
    static final String AES13 = "TLS_AES_128_GCM_SHA256";

    static final class Rules implements AlgorithmConstraints {
        String denied;
        boolean quiet;
        int offeredXdh, offeredEc;
        boolean checked;
        final String[] values = new String[6];
        final String[] dh = new String[5];
        private boolean inspect(String name, AlgorithmParameters params) {
            try {
                if (!name.equals(params.getAlgorithm())) throw new AssertionError(name);
                byte[] der = params.getEncoded();
                if (name.equals("DiffieHellman")) {
                    javax.crypto.spec.DHParameterSpec spec =
                            params.getParameterSpec(javax.crypto.spec.DHParameterSpec.class);
                    int bits = spec.getP().bitLength();
                    int index = bits == 2048 ? 0 : bits == 3072 ? 1 : bits == 4096 ? 2 : bits == 6144 ? 3 : 4;
                    dh[index] = bits + "/" + spec.getG() + "/" + spec.getL() + "/" + java.util.Arrays.hashCode(der);
                    return denied.equals("deny-dh") || denied.equals("deny-small-dh") && bits < 3072;
                }
                if (name.equals("EC")) {
                    ECParameterSpec ec = params.getParameterSpec(ECParameterSpec.class);
                    int bits = ec.getCurve().getField().getFieldSize();
                    String id = params.getParameterSpec(ECGenParameterSpec.class).getName();
                    if (ec.getOrder().bitLength() != bits || ec.getCofactor() != 1)
                        throw new AssertionError(id);
                    if (denied.equals("params")) {
                        values[bits == 256 ? 0 : bits == 384 ? 1 : 2] =
                                "curve " + id + "/" + bits + "/" + java.util.Arrays.hashCode(der)
                                + "/" + ec.getGenerator().getAffineX().bitLength();
                    }
                    return denied.equals("deny-p256") && bits == 256;
                }
                PSSParameterSpec pss = params.getParameterSpec(PSSParameterSpec.class);
                int salt = pss.getSaltLength();
                String digest = pss.getDigestAlgorithm();
                if (!digest.equals(((MGF1ParameterSpec) pss.getMGFParameters()).getDigestAlgorithm())
                        || !"MGF1".equals(pss.getMGFAlgorithm()) || pss.getTrailerField() != 1)
                    throw new AssertionError(digest);
                if (denied.equals("params")) {
                    values[salt == 32 ? 3 : salt == 48 ? 4 : 5] =
                            "pss " + digest + "/" + salt + "/" + java.util.Arrays.hashCode(der);
                }
                return denied.equals("deny-pss256") && salt == 32;
            } catch (Exception e) {
                throw new AssertionError(e);
            }
        }
        CryptoPrimitive usage = CryptoPrimitive.KEY_AGREEMENT;

        public boolean permits(Set<CryptoPrimitive> operations, String name, AlgorithmParameters params) {
            if (name.equals("DiffieHellman") && denied != null && (denied.endsWith("-dh") || denied.equals("params"))) {
                if (!operations.contains(CryptoPrimitive.KEY_AGREEMENT) || params == null)
                    throw new AssertionError("missing DH parameters");
                if (inspect(name, params)) {
                    checked = true;
                    return false;
                }
            }
            if (params != null && (name.equals("EC") || name.equals("RSASSA-PSS"))
                    && ("params".equals(denied) || "deny-p256".equals(denied) || "deny-pss256".equals(denied))) {
                if (inspect(name, params)) {
                    checked = true;
                    return false;
                }
            }
            if (!name.equals(denied)) return true;
            if (operations.size() != 1 || !operations.contains(usage)
                    || params != null) throw new AssertionError(name);
            checked = true;
            return false;
        }

        public boolean permits(Set<CryptoPrimitive> operations, Key key) {
            if (denied != null && denied.startsWith("shares-") && operations.contains(CryptoPrimitive.KEY_AGREEMENT)) {
                if (key.getAlgorithm().equals("XDH")) offeredXdh++;
                else if (key.getAlgorithm().equals("EC")) offeredEc++;
                else throw new AssertionError(key.getAlgorithm());
                return !denied.equals("shares-all") && !denied.equals("shares-" + key.getAlgorithm());
            }
            if (denied != null && denied.startsWith("ephemeral") && operations.contains(CryptoPrimitive.KEY_AGREEMENT)) {
                if (operations.size() != 1 || !(key instanceof java.security.PublicKey)
                        || key.getEncoded().length == 0) throw new AssertionError("invalid agreement key");
                if (denied.endsWith("-p256")) {
                    java.security.interfaces.ECPublicKey ec = (java.security.interfaces.ECPublicKey) key;
                    if (ec.getParams().getCurve().getField().getFieldSize() != 256
                            || ec.getW().getAffineX().signum() < 0 || ec.getW().getAffineY().signum() < 0)
                        throw new AssertionError("invalid EC key");
                }
                if (denied.endsWith("-dh")) {
                    javax.crypto.interfaces.DHPublicKey dh = (javax.crypto.interfaces.DHPublicKey) key;
                    if (dh.getY().signum() <= 0 || dh.getY().compareTo(dh.getParams().getP()) >= 0)
                        throw new AssertionError("invalid DH key");
                }
                // OpenSSL 3.0 offers one TLS 1.3 share. JSSE may offer two
                // or send another after a retry. Validate each key, compare
                // the first share and the resulting handshake decision.
                if (!"X.509".equals(key.getFormat())) throw new AssertionError(key.getFormat());
                if (!quiet && (!checked || !denied.endsWith("-13")))
                    System.out.println("peer/" + denied + "/" + key.getAlgorithm() + "/" + key.getFormat());
                checked = true;
                return !denied.contains("deny");
            }
            if ("deny-small-dh".equals(denied) && key instanceof javax.crypto.interfaces.DHPublicKey)
                return ((javax.crypto.interfaces.DHPublicKey) key).getParams().getP().bitLength() >= 3072;
            return true;
        }
        public boolean permits(Set<CryptoPrimitive> operations, String name, Key key,
                AlgorithmParameters params) { return true; }
    }

    static String negotiate(boolean onClient, boolean implicit, String denied, boolean fallback)
            throws Exception {
        SSLContext context = SslEnginePair.context();
        SSLEngine client = context.createSSLEngine("localhost", 443);
        SSLEngine server = context.createSSLEngine();
        client.setUseClientMode(true);
        server.setUseClientMode(false);
        for (SSLEngine engine : new SSLEngine[]{client, server}) {
            engine.setEnabledProtocols(fallback ? new String[]{TLS13, TLS12} : new String[]{TLS12});
            engine.setEnabledCipherSuites(fallback ? new String[]{AES13, AES12} : new String[]{denied.endsWith("-dh") ? DHE12 : AES12});
        }
        SSLEngine constrained = onClient ? client : server;
        SSLParameters parameters = constrained.getSSLParameters();
        Rules rules = new Rules();
        parameters.setAlgorithmConstraints(rules);
        constrained.setSSLParameters(parameters);
        // The decision must see policy changes made after setSSLParameters.
        rules.denied = denied;
        if (denied.startsWith("rsa_") || denied.equals("SHA256withRSA"))
            rules.usage = CryptoPrimitive.SIGNATURE;
        ByteBuffer toClient = ByteBuffer.allocate(65536);
        ByteBuffer toServer = ByteBuffer.allocate(65536);
        ByteBuffer app = ByteBuffer.allocate(65536);
        toClient.flip();
        toServer.flip();
        try {
            if (implicit) {
                toServer.clear();
                client.wrap(ByteBuffer.allocate(0), toServer);
                toServer.flip();
            } else {
                client.beginHandshake();
            }
            server.beginHandshake();
            for (int i = 0; i < 100; i++) {
                boolean progress = SslEnginePair.step(client, toClient, toServer, app)
                        | SslEnginePair.step(server, toServer, toClient, app);
                if (client.getHandshakeStatus() == SSLEngineResult.HandshakeStatus.NOT_HANDSHAKING
                        && server.getHandshakeStatus() == SSLEngineResult.HandshakeStatus.NOT_HANDSHAKING)
                    return client.getSession().getProtocol() + " " + client.getSession().getCipherSuite();
                if (!progress) break;
            }
            throw new AssertionError("stalled handshake");
        } catch (SSLException expected) {
            return "rejected";
        } finally {
            if (denied.equals("params")) System.out.println(java.util.Arrays.toString(rules.values));
            if (denied.equals("params-dh") || denied.equals("params"))
                System.out.println("dh " + java.util.Arrays.toString(rules.dh));
            System.out.println(denied + " checked " + rules.checked);
            int n = fallback ? 2 : 1;
            if (constrained.getEnabledProtocols().length != n || constrained.getEnabledCipherSuites().length != n)
                throw new AssertionError("settings changed");
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(CryptoPrimitive.values().length + "/" + CryptoPrimitive.valueOf("KEY_AGREEMENT"));
        System.out.println(negotiate(true, false, "params", false));
        System.out.println(negotiate(true, false, "params-dh", false));
        System.out.println(negotiate(false, false, "deny-small-dh", false));
        System.out.println(negotiate(false, false, "deny-dh", false));
        System.out.println(negotiate(true, false, "deny-dh", false));
        for (boolean client : new boolean[]{true, false}) {
            for (String type : new String[]{"-dh", "-ec", "-13"}) {
                for (String mode : new String[]{"ephemeral", "ephemeral-deny"}) {
                    System.out.println(client + type + "/" + negotiate(client, false, mode + type, type.equals("-13")));
                }
            }
            System.out.println(negotiate(client, false, "secp256r1", false));
            System.out.println(negotiate(client, false, "rsa_pss_rsae_sha256", false));
            System.out.println(negotiate(client, false, "SHA256withRSA", false));
            System.out.println(negotiate(client, false, TLS12, false));
            System.out.println(negotiate(client, client, AES12, false));
            System.out.println(negotiate(client, false, TLS13, true));
            System.out.println(negotiate(client, client, AES13, true));
        }
    }
}

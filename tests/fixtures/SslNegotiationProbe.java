import java.nio.ByteBuffer;
import javax.net.ssl.*;

public class SslNegotiationProbe {
    static void configure(SSLEngine engine, String[] groups, String[] schemes) {
        SSLParameters parameters = engine.getSSLParameters();
        parameters.setNamedGroups(groups);
        parameters.setSignatureSchemes(schemes);
        engine.setSSLParameters(parameters);
    }

    static boolean negotiate(SSLContext context, String protocol, String[] clientGroups,
            String[] serverGroups, String[] clientSchemes, String[] serverSchemes) throws Exception {
        return negotiate(context, protocol, clientGroups, serverGroups, clientSchemes, serverSchemes, null);
    }

    static boolean negotiate(SSLContext context, String protocol, String[] clientGroups,
            String[] serverGroups, String[] clientSchemes, String[] serverSchemes, String denied) throws Exception {
        SSLEngine client = context.createSSLEngine("localhost", 443);
        SSLEngine server = context.createSSLEngine();
        client.setUseClientMode(true);
        server.setUseClientMode(false);
        String cipher = protocol.equals("TLSv1.3") ? "TLS_AES_128_GCM_SHA256"
                : "TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256";
        for (SSLEngine engine : new SSLEngine[]{client, server}) {
            engine.setEnabledProtocols(new String[]{protocol});
            engine.setEnabledCipherSuites(new String[]{cipher});
        }
        configure(client, clientGroups, clientSchemes);
        configure(server, serverGroups, serverSchemes);
        SslConstraintsProbe.Rules rules = new SslConstraintsProbe.Rules();
        if (denied != null) {
            rules.denied = denied;
            if (denied.startsWith("rsa_") || denied.equals("RSA")) rules.usage = java.security.CryptoPrimitive.SIGNATURE;
            SSLParameters p = client.getSSLParameters();
            p.setAlgorithmConstraints(rules);
            client.setSSLParameters(p);
        }
        ByteBuffer toClient = ByteBuffer.allocate(65536);
        ByteBuffer toServer = ByteBuffer.allocate(65536);
        ByteBuffer data = ByteBuffer.allocate(65536);
        toClient.flip();
        toServer.flip();
        try {
            client.beginHandshake();
            server.beginHandshake();
            for (int i = 0; i < 100; i++) {
                boolean progress = SslCipherOrderProbe.step(client, toClient, toServer, data)
                        | SslCipherOrderProbe.step(server, toServer, toClient, data);
                if (client.getHandshakeStatus() == SSLEngineResult.HandshakeStatus.NOT_HANDSHAKING
                        && server.getHandshakeStatus() == SSLEngineResult.HandshakeStatus.NOT_HANDSHAKING) {
                    return true;
                }
                if (!progress) break;
            }
        } catch (SSLException e) {
            return false;
        } finally {
            if (denied != null && !rules.checked) throw new AssertionError("constraint skipped " + denied);
        }
        throw new AssertionError("stalled handshake");
    }

    // Feed the same two-share ClientHello to both implementations. OpenSSL
    // 3.0 clients send just one share, so generate this input with OpenJDK.
    static void clientHello() throws Exception {
        SSLEngine engine = SslEnginePair.context().createSSLEngine();
        engine.setUseClientMode(true);
        engine.setEnabledProtocols(new String[]{"TLSv1.3"});
        configure(engine, new String[]{"x25519", "secp256r1"}, null);
        ByteBuffer record = ByteBuffer.allocate(65536);
        engine.wrap(ByteBuffer.allocate(0), record);
        System.out.write(record.array(), 0, record.position());
        System.out.flush();
    }

    static void serverShare(String denied, int expected) throws Exception {
        SSLEngine server = SslEnginePair.context().createSSLEngine();
        server.setUseClientMode(false);
        server.setEnabledProtocols(new String[]{"TLSv1.3"});
        SslConstraintsProbe.Rules rules = new SslConstraintsProbe.Rules();
        rules.denied = denied;
        SSLParameters parameters = server.getSSLParameters();
        parameters.setNamedGroups(new String[]{"x25519", "secp256r1"});
        parameters.setAlgorithmConstraints(rules);
        server.setSSLParameters(parameters);
        ByteBuffer hello = ByteBuffer.wrap(SslNegotiationProbe.class.getResourceAsStream("/hello.bin").readAllBytes());
        ByteBuffer reply = ByteBuffer.allocate(65536);
        reply.flip();
        server.beginHandshake();
        for (int i = 0; i < 20 && !reply.hasRemaining(); i++)
            SslEnginePair.step(server, hello, reply, ByteBuffer.allocate(65536));
        if (rules.offeredXdh != 1 || rules.offeredEc != 1)
            throw new AssertionError(denied + "/" + rules.offeredXdh + "/" + rules.offeredEc);
        // Record and handshake headers, legacy version, random and session ID.
        if (reply.get(0) != 22 || reply.get(5) != 2) throw new AssertionError("missing ServerHello");
        reply.position(44 + (reply.get(43) & 255) + 3);
        int end = (reply.getShort() & 65535) + reply.position();
        while (reply.position() < end) {
            int type = reply.getShort() & 65535;
            int size = reply.getShort() & 65535;
            if (type == 51) {
                int group = reply.getShort() & 65535;
                if (size <= 4 || group != expected) throw new AssertionError(denied + "/" + group);
                System.out.println(denied + " selected " + group);
                return;
            }
            reply.position(reply.position() + size);
        }
        throw new AssertionError("no server share");
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 0) {
            clientHello();
            return;
        }
        serverShare("shares-XDH", 23);
        serverShare("shares-EC", 29);
        String[] x = {"x25519"};
        String[] p = {"secp256r1"};
        String[] rsa = {"rsa_pss_rsae_sha256"};
        String[] rsa384 = {"rsa_pss_rsae_sha384"};
        String[] mixed = {"unknown", "x25519", "secp256r1"};
        for (String protocol : new String[]{"TLSv1.2", "TLSv1.3"}) {
            // Use a new context per case so the reference JVM always does a full handshake.
            System.out.println(protocol);
            String[] groups = {"x25519", "secp256r1"};
            String[] schemes = {"rsa_pss_rsae_sha256", "rsa_pss_rsae_sha384"};
            // Constrain only the client policy and pin the server to a single candidate.
            System.out.println("P-256 peer " + negotiate(SslEnginePair.context(), protocol, p, p, rsa, rsa, "ephemeral-p256"));
            System.out.println("P-256 peer veto " + negotiate(SslEnginePair.context(), protocol, p, p, rsa, rsa, "ephemeral-deny-p256"));
            System.out.println("EC params veto " + negotiate(SslEnginePair.context(), protocol, groups, p, rsa, rsa, "deny-p256"));
            System.out.println("EC params fallback " + negotiate(SslEnginePair.context(), protocol, groups, x, rsa, rsa, "deny-p256"));
            System.out.println("PSS params veto " + negotiate(SslEnginePair.context(), protocol, x, x, schemes, rsa, "deny-pss256"));
            System.out.println("PSS params fallback " + negotiate(SslEnginePair.context(), protocol, x, x, schemes, rsa384, "deny-pss256"));
            System.out.println("default group veto " + negotiate(SslEnginePair.context(), protocol, null, x, null, rsa, x[0]));
            System.out.println("default group fallback " + negotiate(SslEnginePair.context(), protocol, null, p, null, rsa, x[0]));
            System.out.println("default scheme veto " + negotiate(SslEnginePair.context(), protocol, null, x, null, rsa, rsa[0]));
            System.out.println("default scheme fallback " + negotiate(SslEnginePair.context(), protocol, null, x, null, rsa384, rsa[0]));
            System.out.println("group algorithm veto " + negotiate(SslEnginePair.context(), protocol, null, x, null, rsa, "XDH"));
            System.out.println("key algorithm veto " + negotiate(SslEnginePair.context(), protocol, null, x, null, rsa, "RSA"));
            System.out.println("blocked group " + negotiate(SslEnginePair.context(), protocol, groups, x, rsa, rsa, x[0]));
            System.out.println("allowed group " + negotiate(SslEnginePair.context(), protocol, groups, p, rsa, rsa, x[0]));
            System.out.println("blocked scheme " + negotiate(SslEnginePair.context(), protocol, x, x, schemes, rsa, rsa[0]));
            System.out.println("allowed scheme " + negotiate(SslEnginePair.context(), protocol, x, x, schemes, rsa384, rsa[0]));
            System.out.println("match " + negotiate(SslCipherOrderProbe.context(), protocol, x, x, rsa, rsa));
            System.out.println("case " + negotiate(SslCipherOrderProbe.context(), protocol, new String[]{"X25519"}, x, rsa, rsa));
            System.out.println("groups " + negotiate(SslCipherOrderProbe.context(), protocol, p, x, rsa, rsa));
            System.out.println("schemes " + negotiate(SslCipherOrderProbe.context(), protocol, p, p, rsa, rsa384));
            System.out.println("mixed " + negotiate(SslCipherOrderProbe.context(), protocol, mixed, p, null, null));
            System.out.println("separator " + negotiate(SslCipherOrderProbe.context(), protocol, new String[]{"x25519:secp256r1"}, p, null, null));
            System.out.println("empty " + negotiate(SslCipherOrderProbe.context(), protocol, new String[0], x, null, null));
            System.out.println("unknown " + negotiate(SslCipherOrderProbe.context(), protocol, x, x, new String[]{"unknown"}, null));
            System.out.println("defaults " + negotiate(SslCipherOrderProbe.context(), protocol, null, null, null, null));
        }
    }
}

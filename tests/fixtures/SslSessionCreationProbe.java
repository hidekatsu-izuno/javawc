import java.nio.ByteBuffer;
import javax.net.ssl.*;

public class SslSessionCreationProbe {
    enum Finish { CLOSE, DISCARD, INVALIDATE }

    static boolean negotiate(SSLContext context, String protocol, int port,
            boolean allowClient, boolean allowServer) throws Exception {
        return negotiate(context, context, protocol, port, allowClient, allowServer, Finish.CLOSE);
    }

    static boolean negotiate(SSLContext context, SSLContext endpoint, String protocol, int port,
            boolean allowClient, boolean allowServer, Finish finish) throws Exception {
        SSLEngine client = context.createSSLEngine("localhost", port);
        SSLEngine server = endpoint.createSSLEngine();
        client.setUseClientMode(true);
        server.setUseClientMode(false);
        String cipher = protocol.equals("TLSv1.3") ? "TLS_AES_128_GCM_SHA256"
                : "TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256";
        for (SSLEngine engine : new SSLEngine[]{client, server}) {
            engine.setEnabledProtocols(new String[]{protocol});
            engine.setEnabledCipherSuites(new String[]{cipher});
        }
        client.setEnableSessionCreation(false);
        if (allowClient) client.setEnableSessionCreation(true);
        server.setEnableSessionCreation(allowServer);
        ByteBuffer toClient = ByteBuffer.allocate(65536);
        ByteBuffer toServer = ByteBuffer.allocate(65536);
        ByteBuffer data = ByteBuffer.allocate(65536);
        toClient.flip();
        toServer.flip();
        try {
            client.beginHandshake();
            server.beginHandshake();
            for (int i = 0; i < 100; i++) {
                boolean progress = SslEnginePair.step(client, toClient, toServer, data)
                        | SslEnginePair.step(server, toServer, toClient, data);
                if (client.getHandshakeStatus() == SSLEngineResult.HandshakeStatus.NOT_HANDSHAKING
                        && server.getHandshakeStatus() == SSLEngineResult.HandshakeStatus.NOT_HANDSHAKING) {
                    // Consume post-handshake TLS 1.3 tickets before opening the next engine.
                    while (toClient.hasRemaining()) {
                        if (client.unwrap(toClient, data).bytesConsumed() == 0)
                            throw new AssertionError("stalled ticket");
                    }
                    if (finish == Finish.INVALIDATE) client.getSession().invalidate();
                    if (finish != Finish.CLOSE) return true;
                    for (SSLEngine from : new SSLEngine[]{client, server}) {
                        SSLEngine to = from == client ? server : client;
                        from.closeOutbound();
                        toClient.clear();
                        from.wrap(ByteBuffer.allocate(0), toClient);
                        toClient.flip();
                        while (toClient.hasRemaining()) {
                            if (to.unwrap(toClient, data).bytesConsumed() == 0)
                                throw new AssertionError("stalled shutdown");
                        }
                    }
                    return true;
                }
                if (!progress) {
                    // Older JSSE versions report a failed delegated task on the
                    // next wrap/unwrap even when neither peer has bytes ready.
                    client.unwrap(toClient, data);
                    server.unwrap(toServer, data);
                    break;
                }
            }
        } catch (SSLException e) {
            return false;
        }
        throw new AssertionError(protocol + " stalled handshake " + client.getHandshakeStatus()
                + "/" + server.getHandshakeStatus() + " " + toClient.remaining() + "/" + toServer.remaining());
    }

    public static void main(String[] args) throws Exception {
        for (String protocol : new String[]{"TLSv1.2", "TLSv1.3"}) {
            SSLContext context = SslEnginePair.context();
            System.out.println(protocol);
            System.out.println("client " + negotiate(context, protocol, 443, false, true));
            System.out.println("server " + negotiate(context, protocol, 443, true, false));
            System.out.println("fresh " + negotiate(context, protocol, 443, true, true));
            System.out.println("port " + negotiate(context, protocol, 444, false, true));
            System.out.println("resume " + negotiate(context, protocol, 443, false, false));
            // Replace the server context after caching a session on a separate port.
            System.out.println("seed " + negotiate(context, protocol, 445, true, true));
            System.out.println("fallback " + negotiate(context, SslEnginePair.context(),
                    protocol, 445, false, true, Finish.CLOSE));
            System.out.println("discard " + negotiate(context, context, protocol, 446, true, true, Finish.DISCARD));
            System.out.println("reuse " + negotiate(context, context, protocol, 446, false, false, Finish.DISCARD));
            System.out.println("again " + negotiate(context, protocol, 446, false, false));
            System.out.println("invalidate " + negotiate(context, context, protocol, 447, true, true, Finish.INVALIDATE));
            System.out.println("revoked " + negotiate(context, protocol, 447, false, true));
        }
    }
}

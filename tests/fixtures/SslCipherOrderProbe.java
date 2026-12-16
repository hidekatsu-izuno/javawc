import java.io.InputStream;
import java.nio.ByteBuffer;
import java.security.KeyStore;
import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLEngine;
import javax.net.ssl.SSLEngineResult;
import javax.net.ssl.SSLParameters;
import javax.net.ssl.SSLServerSocket;
import javax.net.ssl.SSLSocket;
import javax.net.ssl.TrustManagerFactory;

public class SslCipherOrderProbe {
    static SSLContext context() throws Exception {
        char[] password = "javawc-fixture".toCharArray();
        KeyStore keys = KeyStore.getInstance("PKCS12");
        try (InputStream input = SslCipherOrderProbe.class.getResourceAsStream("/cipher-order.p12")) {
            keys.load(input, password);
        }
        KeyManagerFactory managers = KeyManagerFactory.getInstance("SunX509");
        managers.init(keys, password);
        TrustManagerFactory trust = TrustManagerFactory.getInstance("PKIX");
        trust.init(keys);
        SSLContext context = SSLContext.getInstance("TLS");
        context.init(managers.getKeyManagers(), trust.getTrustManagers(), null);
        return context;
    }

    static boolean step(SSLEngine engine, ByteBuffer incoming, ByteBuffer outgoing, ByteBuffer app)
            throws Exception {
        SSLEngineResult.HandshakeStatus status = engine.getHandshakeStatus();
        if (status == SSLEngineResult.HandshakeStatus.NEED_TASK) {
            Runnable task;
            while ((task = engine.getDelegatedTask()) != null) {
                task.run();
            }
            return true;
        }
        if (status == SSLEngineResult.HandshakeStatus.NEED_WRAP) {
            outgoing.compact();
            SSLEngineResult result = engine.wrap(ByteBuffer.allocate(0), outgoing);
            outgoing.flip();
            return result.bytesProduced() != 0 || result.getHandshakeStatus() != status;
        }
        if ((status == SSLEngineResult.HandshakeStatus.NEED_UNWRAP && incoming.hasRemaining())
                || status.name().equals("NEED_UNWRAP_AGAIN")) {
            SSLEngineResult result = engine.unwrap(incoming, app);
            app.clear();
            return result.bytesConsumed() != 0 || result.getHandshakeStatus() != status;
        }
        return false;
    }

    static String negotiate(String version, String a, String b, boolean local) throws Exception {
        SSLContext context = context();
        SSLEngine client = context.createSSLEngine();
        SSLEngine server = context.createSSLEngine();
        client.setUseClientMode(true);
        server.setUseClientMode(false);
        client.setEnabledProtocols(new String[] {version});
        server.setEnabledProtocols(new String[] {version});
        client.setEnabledCipherSuites(new String[] {a, b});
        SSLParameters sending = client.getSSLParameters();
        sending.setMaximumPacketSize(1024);
        sending.setEnableRetransmissions(local);
        client.setSSLParameters(sending);
        SSLParameters parameters = server.getSSLParameters();
        parameters.setProtocols(new String[] {version});
        parameters.setCipherSuites(new String[] {b, a});
        parameters.setUseCipherSuitesOrder(local);
        server.setSSLParameters(parameters);
        if (server.getSSLParameters().getUseCipherSuitesOrder() != local) {
            throw new AssertionError("Server parameters lost the cipher order");
        }
        client.beginHandshake();
        server.beginHandshake();
        ByteBuffer toClient = ByteBuffer.allocate(64 * 1024);
        ByteBuffer toServer = ByteBuffer.allocate(64 * 1024);
        ByteBuffer clientApp = ByteBuffer.allocate(64 * 1024);
        ByteBuffer serverApp = ByteBuffer.allocate(64 * 1024);
        toClient.flip();
        toServer.flip();
        for (int i = 0; i < 128; i++) {
            boolean progressed = step(client, toClient, toServer, clientApp)
                    | step(server, toServer, toClient, serverApp);
            if (client.getHandshakeStatus() == SSLEngineResult.HandshakeStatus.NOT_HANDSHAKING
                    && server.getHandshakeStatus() == SSLEngineResult.HandshakeStatus.NOT_HANDSHAKING) {
                String cipher = server.getSession().getCipherSuite();
                if (!cipher.equals(client.getSession().getCipherSuite())) {
                    throw new AssertionError("Client and server sessions differ");
                }
                ByteBuffer data = ByteBuffer.allocate(5000);
                int records = 0;
                while (data.hasRemaining()) {
                    toServer.clear();
                    SSLEngineResult sent = client.wrap(data, toServer);
                    if (sent.bytesConsumed() == 0 || sent.bytesProduced() > 1024) {
                        throw new AssertionError("Unexpected TLS record " + sent);
                    }
                    toServer.flip();
                    serverApp.clear();
                    SSLEngineResult read = server.unwrap(toServer, serverApp);
                    if (toServer.hasRemaining() || read.bytesProduced() != sent.bytesConsumed()) {
                        throw new AssertionError("Unexpected TLS payload " + read);
                    }
                    records++;
                }
                if (records < 5) throw new AssertionError("Unfragmented application data");
                return cipher;
            }
            if (!progressed) {
                throw new AssertionError("Handshake stalled " + client.getHandshakeStatus()
                        + " " + server.getHandshakeStatus());
            }
        }
        throw new AssertionError("Handshake did not complete");
    }

    public static void main(String[] args) throws Exception {
        SSLParameters parameters = new SSLParameters();
        System.out.println("fresh=" + parameters.getUseCipherSuitesOrder());
        parameters.setUseCipherSuitesOrder(true);
        System.out.println("set=" + parameters.getUseCipherSuitesOrder());
        SSLContext context = context();
        SSLEngine engine = context.createSSLEngine();
        System.out.println("defaults=" + context.getDefaultSSLParameters().getUseCipherSuitesOrder()
                + "," + context.getSupportedSSLParameters().getUseCipherSuitesOrder()
                + "," + engine.getSSLParameters().getUseCipherSuitesOrder());
        engine.setSSLParameters(parameters);
        parameters.setUseCipherSuitesOrder(false);
        System.out.println("engine-copy=" + engine.getSSLParameters().getUseCipherSuitesOrder());
        try (SSLSocket socket = (SSLSocket) context.getSocketFactory().createSocket();
             SSLServerSocket listener = (SSLServerSocket) context.getServerSocketFactory().createServerSocket()) {
            System.out.println("socket-defaults=" + socket.getSSLParameters().getUseCipherSuitesOrder()
                    + "," + listener.getSSLParameters().getUseCipherSuitesOrder());
            socket.setSSLParameters(parameters);
            listener.setSSLParameters(parameters);
            parameters.setUseCipherSuitesOrder(true);
            System.out.println("socket-copy=" + socket.getSSLParameters().getUseCipherSuitesOrder()
                    + "," + listener.getSSLParameters().getUseCipherSuitesOrder());
        }
        String a = "TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256";
        String b = "TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384";
        System.out.println("TLSv1.2 peer=" + negotiate("TLSv1.2", a, b, false));
        System.out.println("TLSv1.2 local=" + negotiate("TLSv1.2", a, b, true));
        a = "TLS_AES_128_GCM_SHA256";
        b = "TLS_AES_256_GCM_SHA384";
        System.out.println("TLSv1.3 peer=" + negotiate("TLSv1.3", a, b, false));
        System.out.println("TLSv1.3 local=" + negotiate("TLSv1.3", a, b, true));
    }
}

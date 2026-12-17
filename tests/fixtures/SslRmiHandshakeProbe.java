import java.io.InputStream;
import java.io.IOException;
import java.net.ServerSocket;
import java.security.KeyStore;
import javax.net.ssl.*;
import javax.rmi.ssl.SslRMIClientSocketFactory;
import javax.rmi.ssl.SslRMIServerSocketFactory;

public final class SslRmiHandshakeProbe {
    static SSLContext context(String role, boolean anonymous) throws Exception {
        char[] password = "javawc-fixture".toCharArray();
        KeyStore keys = KeyStore.getInstance("PKCS12");
        try (InputStream input = SslRmiHandshakeProbe.class.getResourceAsStream("/" + role + ".p12")) {
            keys.load(input, password);
        }
        KeyManagerFactory managers = KeyManagerFactory.getInstance("SunX509");
        managers.init(keys, password);
        KeyStore peers = KeyStore.getInstance("PKCS12");
        try (InputStream input = SslRmiHandshakeProbe.class.getResourceAsStream("/trust.p12")) {
            peers.load(input, password);
        }
        TrustManagerFactory trust = TrustManagerFactory.getInstance("PKIX");
        trust.init(peers);
        SSLContext context = SSLContext.getInstance("TLS");
        context.init(anonymous ? new KeyManager[0] : managers.getKeyManagers(), trust.getTrustManagers(), null);
        return context;
    }

    private static void exchange(SSLSocket socket, boolean server) throws Exception {
        socket.setSoTimeout(15000);
        java.util.concurrent.CountDownLatch ready = new java.util.concurrent.CountDownLatch(1);
        HandshakeCompletedEvent[] completed = new HandshakeCompletedEvent[1];
        HandshakeCompletedListener listener = event -> {
            completed[0] = event;
            ready.countDown();
        };
        socket.addHandshakeCompletedListener(listener);
        socket.startHandshake();
        SSLSession session = socket.getSession();
        if (!ready.await(10, java.util.concurrent.TimeUnit.SECONDS))
            throw new AssertionError("missing handshake callback");
        socket.removeHandshakeCompletedListener(listener);
        HandshakeCompletedEvent event = completed[0];
        if (event.getSocket() != socket || event.getSession() != session
                || !event.getCipherSuite().equals(session.getCipherSuite())
                || !event.getPeerPrincipal().equals(session.getPeerPrincipal()))
            throw new AssertionError("wrong handshake metadata");
        if (server) {
            if (socket.getInputStream().read() != 42) throw new AssertionError("request");
            socket.getOutputStream().write(73);
            socket.getOutputStream().flush();
        } else {
            socket.getOutputStream().write(42);
            socket.getOutputStream().flush();
            if (socket.getInputStream().read() != 73) throw new AssertionError("response");
        }
        System.out.println(session.getProtocol() + "/" + session.getCipherSuite()
                + "/" + session.getPeerPrincipal().getName());
    }

    public static void main(String[] args) throws Exception {
        boolean anonymous = args[0].equals("anonymous");
        SSLContext ctx = context(anonymous ? "client" : args[0], anonymous);
        String version = args[1];
        String cipher = version.equals("TLSv1.2") ? "TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256"
                : "TLS_AES_128_GCM_SHA256";
        if (args[0].equals("server")) {
            SslRMIServerSocketFactory factory = new SslRMIServerSocketFactory(ctx,
                    new String[] {cipher}, new String[] {version}, true);
            try (ServerSocket server = factory.createServerSocket(0)) {
                server.setSoTimeout(30000);
                System.out.println(server.getLocalPort());
                System.out.flush();
                try (SSLSocket socket = (SSLSocket) server.accept()) {
                    if (args.length == 2) {
                        exchange(socket, true);
                    } else {
                        try {
                            socket.startHandshake();
                            throw new AssertionError("accepted a client without a certificate");
                        } catch (SSLException expected) {
                            System.out.println("rejected");
                        }
                    }
                }
            }
        } else {
            SSLContext.setDefault(ctx);
            System.setProperty("javax.rmi.ssl.client.enabledProtocols", version);
            System.setProperty("javax.rmi.ssl.client.enabledCipherSuites", cipher);
            try (SSLSocket socket = (SSLSocket) new SslRMIClientSocketFactory()
                    .createSocket("127.0.0.1", Integer.parseInt(args[2]))) {
                if (!anonymous) {
                    exchange(socket, false);
                } else {
                    // TLS 1.3 can deliver the alert after the local handshake returns.
                    try {
                        socket.startHandshake();
                        if (socket.getInputStream().read() >= 0) throw new AssertionError();
                    } catch (IOException expected) {
                        if (expected instanceof java.net.SocketTimeoutException) throw expected;
                        // Peer requires a client certificate.
                    }
                    System.out.println("closed");
                }
            }
        }
    }
}

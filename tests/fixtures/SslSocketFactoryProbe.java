import javax.net.ssl.*;
public class SslSocketFactoryProbe {
    public static void main(String[] args) throws Exception {
        Exception cause = new Exception("cause");
        SSLException[] errors = {
            new SSLHandshakeException("handshake", cause),
            new SSLProtocolException("protocol", cause),
            new SSLPeerUnverifiedException("peer", cause),
            new SSLKeyException("key", cause)
        };
        for (SSLException error : errors) {
            System.out.println(error.getMessage() + " " + (error.getCause() == cause));
        }
        System.out.println(SSLEngineResult.Status.class.isEnum());
        System.out.println(SSLEngineResult.HandshakeStatus.class.isEnum());
        SSLContext context = SSLContext.getDefault();
        SSLSocketFactory client = context.getSocketFactory();
        SSLServerSocketFactory server = context.getServerSocketFactory();
        System.out.println(client.getSupportedCipherSuites().length > 0);
        System.out.println(server.getSupportedCipherSuites().length > 0);
        SSLEngine engine = context.createSSLEngine();
        System.out.println(engine.getEnableSessionCreation());
        engine.setEnableSessionCreation(false);
        System.out.println(engine.getEnableSessionCreation());
        System.out.println(context.createSSLEngine("localhost", 443).getEnableSessionCreation());
        try (SSLServerSocket listener = (SSLServerSocket)server.createServerSocket()) {
            System.out.println(listener.getEnableSessionCreation());
            listener.setEnableSessionCreation(false);
            System.out.println(listener.getEnableSessionCreation());
            listener.setEnableSessionCreation(true);
            System.out.println(listener.getEnableSessionCreation());
        }
        try (SSLSocket socket = (SSLSocket)client.createSocket()) {
            System.out.println(socket.getUseClientMode());
            System.out.println(socket.getEnableSessionCreation());
            socket.setEnableSessionCreation(false);
            System.out.println(socket.getEnableSessionCreation());
            SSLParameters params = socket.getSSLParameters();
            params.setEndpointIdentificationAlgorithm("HTTPS");
            socket.setSSLParameters(params);
            System.out.println(socket.getSSLParameters().getEndpointIdentificationAlgorithm());
        }
    }
}

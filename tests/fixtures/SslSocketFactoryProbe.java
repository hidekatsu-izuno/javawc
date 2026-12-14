import javax.net.ssl.*;
public class SslSocketFactoryProbe {
    public static void main(String[] args) throws Exception {
        SSLContext context = SSLContext.getDefault();
        SSLSocketFactory client = context.getSocketFactory();
        SSLServerSocketFactory server = context.getServerSocketFactory();
        System.out.println(client.getSupportedCipherSuites().length > 0);
        System.out.println(server.getSupportedCipherSuites().length > 0);
        try (SSLSocket socket = (SSLSocket)client.createSocket()) {
            System.out.println(socket.getUseClientMode());
            SSLParameters params = socket.getSSLParameters();
            params.setEndpointIdentificationAlgorithm("HTTPS");
            socket.setSSLParameters(params);
            System.out.println(socket.getSSLParameters().getEndpointIdentificationAlgorithm());
        }
    }
}

import java.io.IOException;
import java.net.ServerSocket;
import java.net.Socket;
import java.rmi.server.RMIClientSocketFactory;
import java.rmi.server.RMIServerSocketFactory;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLSocket;
import javax.rmi.ssl.SslRMIClientSocketFactory;
import javax.rmi.ssl.SslRMIServerSocketFactory;

public class SslRmiProbe {
    public static void main(String[] args) throws Exception {
        RMIClientSocketFactory client = new SslRMIClientSocketFactory();
        System.out.println(client.equals(new SslRMIClientSocketFactory()));
        System.out.println(client.hashCode() == client.getClass().hashCode());
        SslRMIServerSocketFactory empty = new SslRMIServerSocketFactory();
        System.out.println(empty.getEnabledProtocols() == null && empty.getEnabledCipherSuites() == null);
        System.out.println(empty.equals(new SslRMIServerSocketFactory(null,null,false)));
        String cipher = "TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256";
        String[] suites = {cipher};
        String[] protocols = {"TLSv1.2"};
        SSLContext context = SSLContext.getDefault();
        SslRMIServerSocketFactory configured = new SslRMIServerSocketFactory(context,suites,protocols,true);
        RMIServerSocketFactory other = new SslRMIServerSocketFactory(context,suites,protocols,true);
        suites[0] = protocols[0] = "changed";
        configured.getEnabledProtocols()[0] = "ignored";
        System.out.println(configured.getEnabledCipherSuites()[0] + ":" + configured.getEnabledProtocols()[0]);
        System.out.println(configured.getNeedClientAuth());
        System.out.println(configured.equals(other) && configured.hashCode() == other.hashCode());
        System.out.println(!configured.equals(empty) && !configured.equals(client));
        try {
            new SslRMIServerSocketFactory(null, new String[]{"invalid"}, false);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("bad protocol");
        }
        try (ServerSocket listener = other.createServerSocket(0)) {
            System.setProperty("javax.rmi.ssl.client.enabledProtocols",",TLSv1.2,,");
            System.setProperty("javax.rmi.ssl.client.enabledCipherSuites",cipher);
            try (Socket socket = client.createSocket("127.0.0.1", listener.getLocalPort());
                 Socket accepted = listener.accept()) {
                SSLSocket outgoing = (SSLSocket)socket;
                SSLSocket incoming = (SSLSocket)accepted;
                System.out.println(outgoing.getUseClientMode() && !incoming.getUseClientMode());
                System.out.println(incoming.getNeedClientAuth());
                System.out.println(incoming.getEnabledCipherSuites()[0] + ":" + incoming.getEnabledProtocols()[0]);
                System.out.println(outgoing.getEnabledCipherSuites()[0] + ":" + outgoing.getEnabledProtocols()[0]);
            }
            System.setProperty("javax.rmi.ssl.client.enabledProtocols","bad");
            try {
                client.createSocket("127.0.0.1", listener.getLocalPort()).close();
                throw new AssertionError();
            } catch (IOException expected) {
                System.out.println(expected.getCause() instanceof IllegalArgumentException);
            }
        }
    }
}

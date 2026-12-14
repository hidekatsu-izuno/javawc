import java.net.http.HttpClient;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLEngine;
import javax.net.ssl.SSLParameters;
import javax.net.ssl.SSLServerSocket;
import javax.net.ssl.SSLSocket;

public class HttpClientPacketProbe {
    static void print(SSLParameters parameters) {
        System.out.println(parameters.getMaximumPacketSize() + " "
                + parameters.getEnableRetransmissions());
    }

    public static void main(String[] args) throws Exception {
        SSLParameters supplied = new SSLParameters();
        SSLContext context = SSLContext.getDefault();
        print(supplied);
        print(context.getDefaultSSLParameters());
        print(context.getSupportedSSLParameters());
        print(HttpClient.newHttpClient().sslParameters());

        supplied.setMaximumPacketSize(1111);
        supplied.setEnableRetransmissions(false);
        HttpClient.Builder builder = HttpClient.newBuilder().sslParameters(supplied);
        supplied.setMaximumPacketSize(2222);
        supplied.setEnableRetransmissions(true);
        HttpClient first = builder.build();
        HttpClient second = builder.sslParameters(supplied).build();
        print(first.sslParameters());
        print(second.sslParameters());
        SSLParameters copy = second.sslParameters();
        copy.setMaximumPacketSize(0);
        copy.setEnableRetransmissions(false);
        print(second.sslParameters());

        try {
            supplied.setMaximumPacketSize(-1);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        print(supplied);
        SSLEngine engine = context.createSSLEngine();
        print(engine.getSSLParameters());
        engine.setSSLParameters(supplied);
        try (SSLSocket socket = (SSLSocket) context.getSocketFactory().createSocket();
             SSLServerSocket listener =
                (SSLServerSocket) context.getServerSocketFactory().createServerSocket()) {
            print(socket.getSSLParameters());
            print(listener.getSSLParameters());
            socket.setSSLParameters(supplied);
            listener.setSSLParameters(supplied);
            supplied.setMaximumPacketSize(0);
            supplied.setEnableRetransmissions(false);
            print(engine.getSSLParameters());
            print(socket.getSSLParameters());
            print(listener.getSSLParameters());
        }
    }
}

import java.net.http.HttpClient;
import java.util.Arrays;
import javax.net.ssl.SSLParameters;

public class HttpClientSslParametersProbe {
    public static void main(String[] args) {
        SSLParameters supplied = new SSLParameters(
                new String[] {"TLS_AES_128_GCM_SHA256"},
                new String[] {"TLSv1.3"});
        supplied.setUseCipherSuitesOrder(true);
        supplied.setEndpointIdentificationAlgorithm("HTTPS");
        supplied.setNeedClientAuth(true);
        supplied.setApplicationProtocols(new String[] {"test"});
        HttpClient.Builder builder = HttpClient.newBuilder().sslParameters(supplied);
        supplied.setUseCipherSuitesOrder(false);
        supplied.setProtocols(new String[] {"TLSv1.2"});
        supplied.setWantClientAuth(true);
        HttpClient client = builder.build();
        SSLParameters first = client.sslParameters();
        print(first);

        first.setUseCipherSuitesOrder(false);
        first.setProtocols(new String[] {"TLSv1.2"});
        first.setWantClientAuth(true);
        SSLParameters second = client.sslParameters();
        print(second);
        System.out.println(first != second);

        supplied.setWantClientAuth(true);
        print(HttpClient.newBuilder().sslParameters(supplied).build().sslParameters());
    }

    private static void print(SSLParameters parameters) {
        System.out.println(Arrays.toString(parameters.getCipherSuites()) + "|"
                + Arrays.toString(parameters.getProtocols()) + "|"
                + parameters.getUseCipherSuitesOrder() + "|"
                + parameters.getEndpointIdentificationAlgorithm() + "|"
                + parameters.getNeedClientAuth() + "|" + parameters.getWantClientAuth() + "|"
                + Arrays.toString(parameters.getApplicationProtocols()));
    }
}

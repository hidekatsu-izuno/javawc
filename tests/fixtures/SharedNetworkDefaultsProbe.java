import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.net.Authenticator;
import java.net.CookieHandler;
import java.net.CookieManager;
import java.net.ProxySelector;
import java.net.PasswordAuthentication;
import java.net.URL;
import java.net.URLConnection;
import java.net.http.HttpClient;
import javax.net.ssl.SSLContext;

public class SharedNetworkDefaultsProbe {
    public interface Access {
        Object[] read() throws Exception;
        void replace(ProxySelector proxy, SSLContext context) throws Exception;
        HttpClient client();
        String callback();
    }

    static class Credentials extends Authenticator {
        @Override protected PasswordAuthentication getPasswordAuthentication() {
            return new PasswordAuthentication(getRequestingHost() + "/" + getRequestingPort(), new char[0]);
        }
    }

    public static void main(String[] args) throws Exception {
        Class<?> body;
        try (InputStream in = SharedNetworkDefaultsProbe.class.getResourceAsStream("/network.bin")) {
            body = MethodHandles.lookup().defineClass(in.readAllBytes());
        }
        Access remote = (Access) body.getConstructor().newInstance();
        ProxySelector proxy = ProxySelector.getDefault();
        SSLContext original = SSLContext.getDefault();
        Object[] initial = remote.read();
        System.out.println("initial " + (initial[0] == proxy) + "/" + (initial[1] == original));

        CookieHandler cookies = new CookieManager();
        Authenticator credentials = new Credentials();
        CookieHandler.setDefault(cookies);
        Authenticator.setDefault(credentials);
        ProxySelector.setDefault(null);
        SSLContext replacement = SSLContext.getInstance("TLS");
        replacement.init(null, null, null);
        SSLContext.setDefault(replacement);
        URLConnection old = new URL("file:/cache").openConnection();
        old.setDefaultUseCaches(false);
        URLConnection.setDefaultUseCaches("HTTP", true);
        Object[] changed = remote.read();
        System.out.println("changed " + (changed[0] == null) + "/" + (changed[1] == replacement)
                + "/" + (changed[2] == cookies) + "/" + (changed[3] == credentials));
        System.out.println("cache " + changed[4] + "/" + changed[5]);
        System.out.println("callback " + remote.callback());
        HttpClient client = remote.client();
        remote.replace(proxy, original);
        System.out.println("restored " + (ProxySelector.getDefault() == proxy)
                + "/" + (SSLContext.getDefault() == original)
                + "/" + (CookieHandler.getDefault() == null) + "/" + (Authenticator.getDefault() == null));
        System.out.println("after " + URLConnection.getDefaultUseCaches("http")
                + "/" + old.getDefaultUseCaches() + "/" + old.getUseCaches());
        System.out.println("client " + (client.sslContext() == replacement)
                + "/" + (remote.client().sslContext() == original));
    }
}

class NetworkDefaultsBody implements SharedNetworkDefaultsProbe.Access {
    public NetworkDefaultsBody() {}

    public Object[] read() throws Exception {
        return new Object[] {ProxySelector.getDefault(), SSLContext.getDefault(),
                CookieHandler.getDefault(), Authenticator.getDefault(),
                URLConnection.getDefaultUseCaches("file"), URLConnection.getDefaultUseCaches("http")};
    }

    public void replace(ProxySelector proxy, SSLContext context) throws Exception {
        ProxySelector.setDefault(proxy);
        SSLContext.setDefault(context);
        CookieHandler.setDefault(null);
        Authenticator.setDefault(null);
        new URL("file:/cache").openConnection().setDefaultUseCaches(true);
        URLConnection.setDefaultUseCaches("http", false);
    }

    public String callback() {
        PasswordAuthentication result = Authenticator.requestPasswordAuthentication(
                "example.invalid", null, 443, "https", "test", "basic");
        return result == null ? "missing" : result.getUserName();
    }

    public HttpClient client() {
        return HttpClient.newHttpClient();
    }
}

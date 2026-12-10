import java.io.InputStream;
import java.net.Authenticator;
import java.net.HttpURLConnection;
import java.net.PasswordAuthentication;
import java.net.URL;

public class UrlAuthenticatorInstanceProbe {
    private static class Credentials extends Authenticator {
        private final String user;
        private int calls;

        Credentials(String user) {
            this.user = user;
        }

        @Override
        protected PasswordAuthentication getPasswordAuthentication() {
            calls++;
            return new PasswordAuthentication(user, "páss".toCharArray());
        }
    }

    private static HttpURLConnection connection(String base, String path) throws Exception {
        HttpURLConnection connection = (HttpURLConnection) new URL(base + path).openConnection();
        connection.setConnectTimeout(2000);
        connection.setReadTimeout(2000);
        return connection;
    }

    private static int response(String base, String path, Authenticator credentials) throws Exception {
        HttpURLConnection connection = connection(base, path);
        connection.setAuthenticator(credentials);
        int status = connection.getResponseCode();
        try (InputStream input = connection.getInputStream()) {
            while (input.read() >= 0) { }
        }
        return status;
    }

    public static void main(String[] args) throws Exception {
        String base = args[0];
        Credentials global = new Credentials("unused");
        Credentials first = new Credentials("secure");
        Credentials second = new Credentials("secure");
        Authenticator.setDefault(global);
        System.out.println("default-identity=" + (Authenticator.getDefault() == global));
        System.out.println("first=" + response(base, "/secure/one", first));
        System.out.println("cached=" + response(base, "/secure/two", first));
        System.out.println("separate=" + response(base, "/secure/three", second));
        System.out.println("count=" + global.calls + ":" + first.calls + ":" + second.calls);

        HttpURLConnection connected = connection(base, "/outside");
        connected.connect();
        try {
            connected.setAuthenticator(first);
        } catch (IllegalStateException expected) {
            System.out.println("connected=" + expected.getMessage());
        }

        try {
            connection(base, "/outside").setAuthenticator(null);
        } catch (NullPointerException expected) {
            System.out.println("null=" + expected.getMessage());
        }

        HttpURLConnection custom = new HttpURLConnection(new URL(base)) {
            @Override public void connect() { }
            @Override public void disconnect() { }
            @Override public boolean usingProxy() { return false; }
        };
        try {
            custom.setAuthenticator(first);
        } catch (UnsupportedOperationException expected) {
            System.out.println("custom=" + expected.getMessage());
        }

        Credentials invalid = new Credentials("wrong");
        try {
            response(base, "/reject/item", invalid);
        } catch (Exception expected) {
            System.out.println("retry=" + expected.getClass().getSimpleName() + ":"
                    + expected.getMessage() + ":" + invalid.calls);
        }
    }
}

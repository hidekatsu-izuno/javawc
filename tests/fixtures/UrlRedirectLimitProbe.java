import java.io.InputStream;
import java.net.Authenticator;
import java.net.HttpURLConnection;
import java.net.PasswordAuthentication;
import java.net.ProtocolException;
import java.net.URL;

public class UrlRedirectLimitProbe {
    static class Credentials extends Authenticator {
        protected PasswordAuthentication getPasswordAuthentication() {
            System.out.println("challenge");
            return new PasswordAuthentication("user", "password".toCharArray());
        }
    }

    public static void main(String[] args) throws Exception {
        System.setProperty("http.maxRedirects", args.length > 1 ? args[0] : "3");
        String base = "http://127.0.0.1:" + args[args.length - 1] + "/redirect-limit/";
        Authenticator.setDefault(new Credentials());
        for (String count : new String[]{"0", "2", "3", "4", "20", "challenge"}) {
            HttpURLConnection connection = (HttpURLConnection) new URL(base + count).openConnection();
            if (count.equals("4")) connection.setRequestMethod("POST");
            System.setProperty("http.maxRedirects", "9");
            try (InputStream input = connection.getInputStream()) {
                System.out.println(count + " ok " + input.read());
            } catch (ProtocolException expected) {
                System.out.println(count + " " + expected.getMessage());
                System.out.println("target " + connection.getURL().getPath()
                        + " " + connection.getRequestMethod());
                System.out.println("challenge-header " + connection.getHeaderField("WWW-Authenticate"));
                try {
                    System.out.println("status " + connection.getResponseCode()
                            + " " + connection.getResponseMessage());
                } catch (java.io.IOException again) {
                    System.out.println("status " + again.getClass().getName() + " " + again.getMessage());
                }
            } finally {
                connection.disconnect();
            }
        }
    }
}

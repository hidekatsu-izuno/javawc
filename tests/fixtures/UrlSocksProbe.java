import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;

public class UrlSocksProbe {
    public static void main(String[] args) throws Exception {
        int port = Integer.parseInt(args[0]);
        Proxy proxy = new Proxy(Proxy.Type.SOCKS, new InetSocketAddress("127.0.0.1", port));
        if (args.length > 1) {
            // Changing user.name after startup distinguishes cached JDK
            // defaults from the older per-connection lookup.
            System.setProperty("user.name", "changed");
            Authenticator.setDefault(new Authenticator() {
                protected PasswordAuthentication getPasswordAuthentication() { return null; }
            });
            for (int i = 0; i < 17; i++) {
                if (i == 16) {
                    Authenticator.setDefault(new Authenticator() {
                        protected PasswordAuthentication getPasswordAuthentication() {
                            throw new IllegalStateException("cancelled");
                        }
                    });
                }
                HttpURLConnection c = (HttpURLConnection)
                        new URL("http://127.0.0.1:8181/check").openConnection(proxy);
                c.setConnectTimeout(30000);
                c.setReadTimeout(4000);
                try {
                    c.connect();
                    System.out.println(i + " " + c.getResponseCode());
                } catch (IOException | IllegalStateException failure) {
                    System.out.println(i + " " + failure.getClass().getName() + " " + failure.getMessage());
                    if (i == 16) {
                        Authenticator.setDefault(null);
                        c.connect();
                        System.out.println("retry " + c.getResponseCode());
                    }
                } finally {
                    c.disconnect();
                }
            }
            return;
        }
        Authenticator.setDefault(new Authenticator() {
            protected PasswordAuthentication getPasswordAuthentication() {
                System.out.println("auth " + getRequestingProtocol() + "/" + getRequestorType()
                        + "/" + getRequestingPrompt() + "/" + getRequestingScheme()
                        + "/" + getRequestingURL() + "/" + (getRequestingPort() == port));
                return new PasswordAuthentication("a:b", "sëcret".toCharArray());
            }
        });
        for (String target : new String[]{"http://127.0.0.1:8181/get?q=1",
                "http://[::1]:8182/ipv6", "http://unresolved.invalid:8183/domain",
                "http://127.0.0.1:8184/redirect", "https://127.0.0.1:8443/post",
                "http://127.0.0.1:8185/refused"}) {
            HttpURLConnection c = (HttpURLConnection)new URL(target).openConnection(proxy);
            c.setConnectTimeout(30000);
            c.setReadTimeout(4000);
            boolean before = c.usingProxy();
            try {
                if (target.endsWith("/post")) {
                    c.setDoOutput(true);
                    c.setFixedLengthStreamingMode(2);
                    try (OutputStream out = c.getOutputStream()) { out.write(new byte[]{65, 66}); }
                } else {
                    c.connect();
                }
                System.out.println("proxy " + before + "/" + c.usingProxy());
                try (BufferedReader reader = new BufferedReader(new InputStreamReader(
                        c.getInputStream(), StandardCharsets.US_ASCII))) {
                    System.out.println(reader.readLine());
                }
            } catch (IOException failure) {
                System.out.println("failed " + target + " " + failure.getClass().getName());
            } finally {
                c.disconnect();
            }
        }
    }
}

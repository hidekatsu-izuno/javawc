import java.net.Authenticator;
import java.net.PasswordAuthentication;
import java.net.HttpURLConnection;
import java.net.Proxy;
import java.net.URI;
import java.net.InetSocketAddress;
import java.net.URL;
import java.net.URLConnection;
import java.net.URLStreamHandler;

public class UrlRedirectHeadersProbe {
    private static String read(java.io.InputStream in) throws java.io.IOException {
        return new java.io.BufferedReader(new java.io.InputStreamReader(in,
                java.nio.charset.StandardCharsets.US_ASCII)).readLine();
    }

    public static void main(String[] args) throws Exception {
        boolean allow = args[0].equals("allow");
        String policy = "sun.net.http.allowRestrictedHeaders";
        if (allow) System.setProperty(policy, "TrUe");
        String base = "http://127.0.0.1:" + args[1];
        Proxy proxy = new Proxy(Proxy.Type.HTTP,
                InetSocketAddress.createUnresolved("127.0.0.1", Integer.parseInt(args[1])));
        URL address = new URL("http://origin.invalid/start");
        try { address.openConnection(null); }
        catch (IllegalArgumentException expected) { System.out.println(expected.getMessage()); }
        HttpURLConnection via = (HttpURLConnection) address.openConnection(proxy);
        System.out.println("proxy " + via.usingProxy());
        System.setProperty(policy, Boolean.toString(!allow));
        HttpURLConnection check = (HttpURLConnection) address.openConnection(Proxy.NO_PROXY);
        for (String name : new String[]{"Access-Control-Request-Headers", "Access-Control-Request-Method",
                "coNNection", "Content-Length", "Content-Transfer-Encoding", "Host", "Keep-Alive",
                "Origin", "Trailer", "Transfer-Encoding", "Upgrade", "Via", "sEc-Test", "Referer"}) {
            check.setRequestProperty(name, "first");
            check.addRequestProperty(name, "second");
            System.out.println(name + " " + check.getRequestProperty(name) + " "
                    + check.getRequestProperties().get(name));
        }
        check.setRequestProperty("Connection", "Close");
        System.out.println("close " + check.getRequestProperty("Connection"));
        via.connect();
        System.out.println("connected proxy " + via.usingProxy());
        try (java.io.InputStream in = via.getInputStream()) {
            System.out.println(read(in));
        } finally {
            via.disconnect();
        }
        System.out.println("disconnected proxy " + via.usingProxy());
        URL redirect = new URL(base + "/same/302");
        HttpURLConnection auto = (HttpURLConnection) redirect.openConnection();
        HttpURLConnection.setFollowRedirects(false);
        HttpURLConnection manual;
        try {
            manual = (HttpURLConnection) redirect.openConnection();
        } finally {
            HttpURLConnection.setFollowRedirects(true);
        }
        try {
            System.out.println("redirect defaults " + auto.getResponseCode() + "/" + manual.getResponseCode());
        } finally {
            auto.disconnect();
            manual.disconnect();
        }
        HttpURLConnection stalled = (HttpURLConnection) new URL(base + "/stall").openConnection();
        stalled.setReadTimeout(200);
        try {
            stalled.getResponseCode();
            throw new AssertionError("Missing read timeout");
        } catch (java.net.SocketTimeoutException expected) {
            System.out.println("read timeout " + expected.bytesTransferred);
        } finally {
            stalled.disconnect();
        }
        Authenticator.setDefault(new Authenticator() {
            protected PasswordAuthentication getPasswordAuthentication() {
                boolean proxyRequest = getRequestorType() == RequestorType.PROXY;
                int proxyPort = Integer.parseInt(args["tunnel".equals(getRequestingPrompt()) ? 2 : 1]);
                System.out.println("auth " + getRequestorType() + " " + getRequestingHost()
                        + " " + (getRequestingPort() == (proxyRequest ? proxyPort : 80))
                        + " " + getRequestingProtocol() + " " + getRequestingPrompt()
                        + " " + getRequestingScheme() + " " + getRequestingURL().getHost());
                return new PasswordAuthentication(proxyRequest ? "proxy" : "origin", "test".toCharArray());
            }
        });
        for (String host : new String[]{"origin.invalid", "target.invalid", "origin.invalid"}) {
            HttpURLConnection auth = (HttpURLConnection)
                    new URL("http://" + host + "/protected").openConnection(proxy);
            auth.setDoOutput(true);
            try (java.io.OutputStream out = auth.getOutputStream()) {
                out.write(new byte[]{65, 66});
            }
            System.out.println("protected " + auth.getResponseCode());
            if (auth.getResponseCode() == 200) {
                try (java.io.InputStream in = auth.getInputStream()) {
                    System.out.println(read(in));
                }
            }
            auth.disconnect();
        }
        HttpURLConnection secure = (HttpURLConnection)
                new URL("https://tunnel.invalid/check").openConnection(proxy);
        try {
            secure.connect();
            throw new AssertionError("rejected tunnel connected");
        } catch (java.io.IOException expected) {
            System.out.println("tunnel rejected");
        } finally {
            secure.disconnect();
        }
        HttpURLConnection tunnel = (HttpURLConnection)
                new URL("https://127.0.0.1:8443/echo").openConnection(proxy);
        tunnel.setRequestProperty("X-Test", "tunnel");
        try (java.io.InputStream in = tunnel.getInputStream()) {
            System.out.println("secure " + read(in));
        } finally {
            tunnel.disconnect();
        }
        Proxy protectedProxy = new Proxy(Proxy.Type.HTTP,
                new InetSocketAddress("127.0.0.1", Integer.parseInt(args[2])));
        for (int attempt = 0; attempt < 3; attempt++) {
            HttpURLConnection protectedTunnel = (HttpURLConnection)
                    new URL("https://127.0.0.1:8443/echo").openConnection(protectedProxy);
            try {
                if (attempt == 0) protectedTunnel.connect();
                if (attempt == 2) {
                    protectedTunnel.setDoOutput(true);
                    protectedTunnel.setFixedLengthStreamingMode(2);
                    try (java.io.OutputStream out = protectedTunnel.getOutputStream()) {
                        out.write(new byte[]{65, 66});
                    }
                }
                try (java.io.InputStream in = protectedTunnel.getInputStream()) {
                    System.out.println("protected tunnel " + read(in));
                }
            } catch (java.io.IOException expected) {
                System.out.println("protected tunnel rejected");
            } finally {
                protectedTunnel.disconnect();
            }
        }
        URL custom = new URL(null, "demo:test", new URLStreamHandler() {
            protected URLConnection openConnection(URL url) { throw new AssertionError(); }
            protected URLConnection openConnection(URL url, Proxy selected) {
                System.out.println("custom " + (selected == Proxy.NO_PROXY) + " "
                        + (selected == proxy) + " " + selected.type());
                return null;
            }
        });
        custom.openConnection(proxy);
        custom.openConnection(Proxy.NO_PROXY);
        String[] names = {"X-Test", "Referer", "Origin", "Authorization", "Cookie", "Cookie2"};
        for (String destination : new String[]{"same", "other"}) {
            for (int status : new int[]{302, 307}) {
                URI uri = URI.create(base + "/" + destination + "/" + status);
                HttpURLConnection connection = (HttpURLConnection) uri.toURL().openConnection(Proxy.NO_PROXY);
                if (connection.usingProxy()) throw new AssertionError();
                connection.setDoOutput(true);
                for (String name : names) {
                    connection.setRequestProperty(name, "probe");
                }
                try (java.io.OutputStream out = connection.getOutputStream()) {
                    out.write(new byte[]{100, 97, 116, 97});
                }
                try (java.io.InputStream in = connection.getInputStream()) {
                    System.out.println("url " + destination + status + " "
                            + read(in));
                } finally {
                    connection.disconnect();
                }
            }
        }
    }
}

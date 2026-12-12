import java.net.ProtocolException;
import java.net.URL;
import java.net.URLConnection;

public final class UrlConnectionStateProbe extends URLConnection {
    private UrlConnectionStateProbe(URL url) {
        super(url);
    }

    @Override public void connect() { connected = true; }

    private void fields() {
        System.out.println(connected + "|" + doInput + "|" + doOutput + "|"
                + allowUserInteraction + "|" + ifModifiedSince + "|" + useCaches);
    }

    private static void values(URLConnection c) {
        System.out.println(c.getDoInput() + "|" + c.getDoOutput() + "|"
                + c.getAllowUserInteraction() + "|" + c.getIfModifiedSince() + "|" + c.getUseCaches());
    }

    private static void checkConnected(URLConnection c) {
        for (int i = 0; i < 6; i++) {
            try {
                switch (i) {
                    case 0: c.setDoInput(false); break;
                    case 1: c.setDoOutput(true); break;
                    case 2: c.setAllowUserInteraction(false); break;
                    case 3: c.setIfModifiedSince(42); break;
                    case 4: c.setUseCaches(true); break;
                    default: c.setRequestProperty("X-Test", "value");
                }
                System.out.println("updated " + i);
            } catch (IllegalStateException expected) {
                System.out.println(i + " " + expected.getMessage());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        URL file = new URL("file:.");
        UrlConnectionStateProbe original = new UrlConnectionStateProbe(file);
        original.fields();
        setDefaultAllowUserInteraction(true);
        System.out.println(getDefaultAllowUserInteraction());
        UrlConnectionStateProbe c = new UrlConnectionStateProbe(null);
        URLConnection http = new URL("http://127.0.0.1:1/").openConnection();
        URLConnection local = file.openConnection();
        URLConnection jar = UrlConnectionStateProbe.class.getResource("UrlConnectionStateProbe.class").openConnection();
        setDefaultAllowUserInteraction(false);
        original.fields();
        c.fields();
        values(local);
        values(http);
        values(jar);
        c.setDoInput(false);
        c.setDoOutput(true);
        c.setAllowUserInteraction(false);
        c.setIfModifiedSince(5000000000L);
        c.setUseCaches(false);
        c.fields();
        c.doInput = true;
        c.doOutput = false;
        c.allowUserInteraction = true;
        c.ifModifiedSince = -12345678910L;
        c.useCaches = true;
        values(c);
        c.connect();
        checkConnected(c);
        jar.connect();
        checkConnected(jar);
        c.fields();
        c.connected = false;
        c.setIfModifiedSince(15);
        c.fields();
        http.setDoInput(false);
        try {
            http.getInputStream();
        } catch (ProtocolException expected) {
            System.out.println(expected.getMessage());
        }
    }
}

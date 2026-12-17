import java.io.ByteArrayInputStream;
import java.io.InputStreamReader;
import java.net.URLDecoder;
import java.net.URLEncoder;
import java.nio.charset.Charset;

@SuppressWarnings("deprecation")
public class StartupEncodingProbe {
    static void report() throws Exception {
        for (String key : new String[]{"file.encoding", "native.encoding", "sun.jnu.encoding",
                "stdout.encoding", "stderr.encoding"}) {
            System.out.print(key + "=" + System.getProperty(key) + " ");
        }
        System.out.println(Charset.defaultCharset().name());
        try (InputStreamReader reader = new InputStreamReader(
                new ByteArrayInputStream(new byte[]{(byte) 0xc3, (byte) 0xa9}))) {
            System.out.println(reader.getEncoding() + ":" + reader.read() + ":" + reader.read());
        }
        System.out.println(URLEncoder.encode("\u00e9"));
        for (String input : new String[]{"plain", "a+b", "%C3%A9"}) {
            String decoded = URLDecoder.decode(input);
            System.out.println(decoded == null ? -1 : (int) decoded.charAt(0));
        }
    }
    public static void main(String[] args) throws Exception {
        if (args.length > 0) {
            System.setProperty("file.encoding", "ISO-8859-1");
            if (args[0].equals("decoder")) {
                System.out.println(URLDecoder.decode("x", "UTF-8"));
            } else {
                System.out.println(URLEncoder.encode("x", "UTF-8"));
            }
            System.setProperty("file.encoding", "UTF-16BE");
        }
        report();
        System.setProperty("file.encoding", "UTF-16BE");
        System.clearProperty("native.encoding");
        report();
        System.setProperties(null);
        report();
    }
}

import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.net.URLEncoder;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;

public class UrlEncoderProbe {
    private interface Conversion {
        String run() throws Exception;
    }

    private static void show(Conversion conversion) throws Exception {
        try {
            System.out.println(conversion.run());
        } catch (Exception error) {
            Throwable cause = error instanceof InvocationTargetException ? error.getCause() : error;
            System.out.println(cause.getClass().getSimpleName() + ":" + cause.getMessage());
        }
    }

    @SuppressWarnings("deprecation")
    public static void main(String[] args) throws Exception {
        String unchanged = new String("azAZ09*-_.");
        System.out.println("identity:" + (URLEncoder.encode(unchanged, "UTF-8") == unchanged));
        System.out.println("spaces:" + URLEncoder.encode(" \"!#$%&'()*+,-./:;<=>?@[\\]^_{}|~ ", "UTF-8"));
        System.out.println("default:" + URLEncoder.encode(" café/😃"));
        System.out.println("utf8:" + URLEncoder.encode(" café/😃", "UTF8"));
        System.out.println("latin:" + URLEncoder.encode("é+z中😃/", "ISO-8859-1"));
        System.out.println("utf16:" + URLEncoder.encode("é x中 A🙂/", "UTF-16"));
        System.out.println("le:" + URLEncoder.encode("é/é", "UTF-16LE"));
        System.out.println("stateful:" + URLEncoder.encode("日A本", "ISO-2022-JP"));
        System.out.println("unpaired:" + URLEncoder.encode(new String(new char[] {'\ud800', 'Z', '\udc00'}), "UTF-8"));
        show(() -> URLEncoder.encode("safe", ""));
        show(() -> URLEncoder.encode("safe", "missing-jdk-charset"));
        show(() -> URLEncoder.encode(null, (String) null));
        show(() -> URLEncoder.encode(null, "missing-jdk-charset"));
        show(() -> URLEncoder.encode(null, "UTF-8"));
        show(() -> URLEncoder.encode("safe", (String) null));
        try {
            Method overload = URLEncoder.class.getMethod("encode", String.class, Charset.class);
            show(() -> (String) overload.invoke(null, "a&ç", StandardCharsets.UTF_8));
            show(() -> (String) overload.invoke(null, "safe", null));
            show(() -> (String) overload.invoke(null, null, StandardCharsets.UTF_8));
        } catch (NoSuchMethodException expected) {
            System.out.println("Charset overload absent");
        }
    }
}

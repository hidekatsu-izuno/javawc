import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;

public class CharsetFallbackProbe {
    public static void main(String[] args) {
        Charset fallback = StandardCharsets.UTF_16BE;
        for (String name : new String[] {"UTF8", "ISO-8859-1", "not-a-charset", "bad name", "", null}) {
            try {
                Charset resolved = Charset.forName(name, fallback);
                System.out.println(name + " " + resolved.name() + " " + (resolved == fallback)
                        + " " + (resolved == StandardCharsets.UTF_8) + " " + Charset.forName(name, null));
            } catch (IllegalArgumentException e) {
                System.out.println(e.getClass().getName() + " " + e.getMessage());
            }
        }
    }
}

import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;

public class Utf32ConstantsProbe {
    public static void main(String[] args) {
        System.out.println(StandardCharsets.UTF_32 == Charset.forName("UTF32"));
        System.out.println(StandardCharsets.UTF_32BE == Charset.forName("UTF_32BE"));
        System.out.println(StandardCharsets.UTF_32LE == Charset.forName("X-UTF-32LE"));
    }
}

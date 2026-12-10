import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;

public final class CharsetDefaultProbe {
    public static void main(String[] args) {
        System.setProperty("file.encoding", "UTF-16LE");
        Charset configured = Charset.defaultCharset();
        System.out.println(configured.name());
        System.out.println(configured == Charset.defaultCharset());
        System.out.println(configured == Charset.forName(configured.name()));
        System.out.println(configured == StandardCharsets.UTF_8);
        System.setProperty("file.encoding", "UTF-16BE");
        System.out.println(configured == Charset.defaultCharset());
    }
}

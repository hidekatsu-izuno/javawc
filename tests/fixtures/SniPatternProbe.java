import javax.net.ssl.SNIHostName;
import javax.net.ssl.SNIMatcher;
import java.util.regex.PatternSyntaxException;

public class SniPatternProbe {
    static void check(String source, String host) {
        SNIMatcher matcher = SNIHostName.createSNIMatcher(source);
        System.out.println(matcher.matches(new SNIHostName(host)));
    }

    public static void main(String[] args) {
        check("(?=www\\.)\\Qwww.example.org\\E", "www.EXAMPLE.org");
        check("([a-z]+)\\.\\1\\.org", "Ab.aB.org");
        check("([a-z]+)\\.\\1\\.org", "ab.cd.org");
        check("example\\.org", "www.example.org");
        check("bücher\\.example", "xn--bcher-kva.example");
        check("BÜCHER\\.example", "xn--bcher-kva.example");
        check("(?u)BÜCHER\\.example", "xn--bcher-kva.example");
        try {
            SNIHostName.createSNIMatcher("[abc");
            throw new AssertionError();
        } catch (PatternSyntaxException e) {
            System.out.println(e.getDescription());
            System.out.println(e.getPattern());
            System.out.println(e.getIndex());
        }
    }
}

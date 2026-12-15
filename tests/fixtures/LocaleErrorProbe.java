import java.util.IllformedLocaleException;
import java.util.Locale;

public class LocaleErrorProbe {
    public static void main(String[] args) throws Exception {
        for (IllformedLocaleException error : new IllformedLocaleException[] {
                new IllformedLocaleException(), new IllformedLocaleException("broken"),
                new IllformedLocaleException(null), new IllformedLocaleException(null, 0),
                new IllformedLocaleException("bad", -7), new IllformedLocaleException("bad", 12)}) {
            System.out.println(error + " index=" + error.getErrorIndex());
            System.out.println(error.initCause(new Exception("cause")).getCause().getMessage());
        }
        try {
            System.out.println(Locale.class.getMethod("caseFoldLanguageTag", String.class).getName());
        } catch (NoSuchMethodException missing) {
            System.out.println("not available");
        }
    }
}

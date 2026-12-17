import java.util.Arrays;
import java.util.Locale;

public class LocaleStreamProbe {
    public static void main(String[] args) {
        Locale[] locales = Locale.getAvailableLocales();
        System.out.println(Locale.availableLocales().count());
        System.out.println(Arrays.equals(locales, Locale.availableLocales().toArray()));
        locales[0] = null;
        System.out.println(Locale.availableLocales().findFirst().isPresent());
        System.out.println(Locale.availableLocales().anyMatch(Locale.JAPAN::equals));
    }
}

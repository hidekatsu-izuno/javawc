import java.util.Locale;

// Run with each target OpenJDK. Preserve legacy variants and provider order.
public class AvailableLocales {
    public static void main(String[] args) {
        for (Locale l : Locale.getAvailableLocales()) {
            System.out.println(String.join("|", l.getLanguage(), l.getScript(),
                    l.getCountry(), l.getVariant()));
        }
    }
}

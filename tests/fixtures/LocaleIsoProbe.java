import java.util.Locale;
import java.util.MissingResourceException;

public class LocaleIsoProbe {
    private static void codes(boolean country) {
        String[] codes = country ? Locale.getISOCountries() : Locale.getISOLanguages();
        int hash = 1;
        for (String code : codes) {
            Locale locale = country ? new Locale("", code) : new Locale(code);
            String three = country ? locale.getISO3Country() : locale.getISO3Language();
            hash = 31 * hash + code.hashCode();
            hash = 31 * hash + three.hashCode();
        }
        String first = codes[0];
        codes[0] = null;
        String[] copy = country ? Locale.getISOCountries() : Locale.getISOLanguages();
        System.out.println(codes.length + "/" + hash + "/" + (copy != codes) + "/" + (copy[0] == first));
    }

    private static void lookup(String lang, String region) {
        Locale locale = new Locale(lang, region);
        try {
            System.out.println(locale.getISO3Language() + "/" + locale.getISO3Country());
        } catch (MissingResourceException error) {
            System.out.println(error.getMessage() + "/" + error.getClassName() + "/" + error.getKey());
        }
    }

    public static void main(String[] args) {
        codes(false);
        codes(true);
        lookup("", "");
        lookup("zzz", "JP");
        lookup("nl", "AN");
        lookup("zz", "US");
        lookup("en", "USA");
        lookup("es", "419");
        lookup("long", "");
    }
}

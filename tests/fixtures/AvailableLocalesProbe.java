import java.util.Locale;

public class AvailableLocalesProbe {
    public static void main(String[] args) {
        Locale[] locales = Locale.getAvailableLocales();
        System.out.println(locales.length);
        // Provider iteration order varies even across runs of the same JDK.
        String[] rows = new String[locales.length];
        int index = 0;
        for (Locale l : locales) {
            rows[index++] = l.getLanguage() + "|" + l.getScript() + "|" + l.getCountry()
                    + "|" + l.getVariant() + "|" + l.hasExtensions();
        }
        java.util.Arrays.sort(rows);
        for (String row : rows) System.out.println(row);
        locales[0] = null;
        System.out.println(Locale.getAvailableLocales()[0] != null);
    }
}

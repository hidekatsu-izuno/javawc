import java.util.Locale;

public class LocaleDisplayNamesProbe {
    public static void main(String[] args) {
        Locale[] subjects = {
            new Locale("ja", "JP"),
            new Locale("zh", "TW"),
            new Locale("he", "IL"),
            new Locale("yi", "419"),
            new Locale("fil", "PH"),
            new Locale("hak", "CN"),
            new Locale("qzzz", "ZX"),
            Locale.ROOT
        };
        Locale[] displays = {
            Locale.ENGLISH,
            Locale.FRANCE,
            new Locale("es", "MX"),
            Locale.JAPANESE,
            new Locale("ru"),
            Locale.GERMAN,
            Locale.ROOT,
            new Locale("qzzz", "ZX")
        };
        for (Locale display : displays) {
            StringBuilder line = new StringBuilder(display.toLanguageTag());
            for (Locale subject : subjects) {
                line.append('|').append(subject.getDisplayLanguage(display))
                    .append('/').append(subject.getDisplayCountry(display));
            }
            System.out.println(line);
        }
        Locale subject = new Locale("en", "GB");
        System.out.println("display:" + subject.getDisplayLanguage() + "/" + subject.getDisplayCountry());
        Locale.setDefault(Locale.GERMANY);
        System.out.println("after:" + subject.getDisplayLanguage() + "/" + subject.getDisplayCountry());
        try {
            subject.getDisplayLanguage(null);
        } catch (NullPointerException e) {
            System.out.println(e.getMessage());
        }
    }
}

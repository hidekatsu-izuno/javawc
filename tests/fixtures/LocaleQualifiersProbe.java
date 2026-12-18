import java.util.Locale;

public class LocaleQualifiersProbe {
    static void show(Locale value, Locale display) {
        System.out.println(value.getDisplayScript(display) + "|"
                + value.getDisplayVariant(display) + "|" + value.getDisplayName(display));
    }

    static void rejectsNull(Runnable call) {
        try {
            call.run();
            throw new AssertionError("missing NullPointerException");
        } catch (NullPointerException expected) {}
    }

    public static void main(String[] args) {
        Locale[] values = {
            Locale.ROOT, new Locale("", "DE"), new Locale("", "", "POSIX__1996_test"),
            new Locale("de", "AT", "1901_1996"), new Locale("ja", "JP", "JP"),
            Locale.forLanguageTag("zh-Hant-TW"), Locale.forLanguageTag("sr-Latn-RS"),
            Locale.forLanguageTag("und-Cyrl"), Locale.forLanguageTag("qzzz-Qaaa-ZX"),
            Locale.forLanguageTag("en-GB-u-foo-ca-japanese-nu-thai"),
            Locale.forLanguageTag("en-US-u-cu-usd-rg-gbzzzz-tz-usnyc"),
            Locale.forLanguageTag("de-DE-u-co-phonebk-hc-h12-xx-unknown"),
            Locale.forLanguageTag("fr-CA-x-private"), Locale.forLanguageTag("und-u-nu-arab")
        };
        for (Locale display : new Locale[]{Locale.US, Locale.JAPAN, Locale.GERMANY,
                Locale.FRANCE, Locale.CHINA, new Locale("ar"), new Locale("eo"), new Locale("qzzz"), Locale.ROOT}) {
            for (Locale value : values) show(value, display);
        }
        Locale.setDefault(Locale.Category.FORMAT, Locale.US);
        Locale.setDefault(Locale.Category.DISPLAY, Locale.JAPAN);
        Locale chinese = Locale.forLanguageTag("zh-Hant-TW");
        System.out.println(chinese.getDisplayScript() + "/" + chinese.getDisplayName());
        Locale posix = new Locale("en", "US", "POSIX");
        System.out.println(posix.getDisplayVariant() + "/" + posix.getDisplayName());
        Locale.setDefault(Locale.Category.DISPLAY, Locale.FRANCE);
        System.out.println(chinese.getDisplayScript() + "/" + chinese.getDisplayName());
        System.out.println(Locale.US.getDisplayVariant(null).length());
        rejectsNull(() -> chinese.getDisplayName(null));
        rejectsNull(() -> chinese.getDisplayScript(null));
        rejectsNull(() -> posix.getDisplayVariant(null));
    }
}

import java.util.IllformedLocaleException;
import java.util.Locale;

public class LocaleBuilderProbe {
    private static void show(Locale locale) {
        System.out.println(locale.toLanguageTag() + " / " + locale.getVariant()
                + " / " + locale.getExtension('x') + " / " + locale.getUnicodeLocaleType("ca"));
    }

    private static void reject(Locale.Builder b, int test) {
        Locale before = b.build();
        try {
            switch (test) {
                case 0: b.setLanguage("a"); break;
                case 1: b.setRegion("Japan"); break;
                case 2: b.setScript("Lat"); break;
                case 3: b.setVariant("POSIX_bad"); break;
                case 4: b.setLanguageTag("zh-Hant-u"); break;
                case 5: b.setExtension('a', "abc_x"); break;
                case 6: b.setExtension('!', null); break;
                case 7: b.setUnicodeLocaleKeyword("nu", "latn-ab"); break;
                case 8: b.setUnicodeLocaleKeyword("cal", null); break;
                case 9: b.addUnicodeLocaleAttribute("ab"); break;
                case 10: b.removeUnicodeLocaleAttribute(""); break;
                case 11: b.setLocale(new Locale("en", "US", "bad")); break;
                case 12: b.setLocale(null); break;
                case 13: b.setLanguageTag(null); break;
                case 14: b.setUnicodeLocaleKeyword(null, "latn"); break;
                case 15: b.addUnicodeLocaleAttribute(null); break;
                case 16: b.removeUnicodeLocaleAttribute(null); break;
            }
            throw new AssertionError("accepted " + test);
        } catch (IllformedLocaleException e) {
            System.out.println(test + " " + e.getMessage() + " / " + e.getErrorIndex());
        } catch (NullPointerException e) {
            System.out.println(test + " null");
        }
        if (!before.equals(b.build())) throw new AssertionError("state changed " + test);
    }

    public static void main(String[] args) {
        Locale.Builder b = new Locale.Builder();
        show(b.build());
        System.out.println(b == b.setLanguage("ZH").setScript("hANT").setRegion("tw")
                .setVariant("POSIX-1901").setExtension('A', "Test_one")
                .setExtension('x', "Test-lvariant-MiXeD"));
        Locale first = b.build();
        show(first);
        show(b.addUnicodeLocaleAttribute("Zulu").addUnicodeLocaleAttribute("alpha")
                .addUnicodeLocaleAttribute("ALPHA").setUnicodeLocaleKeyword("NU", "Hanidec")
                .setUnicodeLocaleKeyword("kn", "").setUnicodeLocaleKeyword("ca", "islamic-civil").build());
        show(b.removeUnicodeLocaleAttribute("zULU").setUnicodeLocaleKeyword("nu", null)
                .setExtension('a', null).build());
        show(b.setExtension('U', "Foo-ca-gregory-ca-buddhist").build());
        show(b.clearExtensions().build());
        show(first);
        show(b.setLanguage(null).setRegion("").setVariant(null).setScript(null).build());
        show(b.setLanguageTag("en-US-u-nu-latn-x-lvariant-WIN").build());
        show(b.clearExtensions().build());
        show(b.setLanguageTag("i-klingon").build());
        show(b.clear().setLocale(Locale.forLanguageTag("de-AT-u-nu-latn")).build());
        for (int i = 0; i < 17; i++) reject(b, i);
        show(b.setLocale(new Locale("ja", "JP", "JP")).build());
        show(b.setLocale(new Locale("th", "TH", "TH")).build());
        show(b.setLocale(new Locale("no", "NO", "NY")).build());
    }
}

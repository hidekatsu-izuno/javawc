import java.util.Locale;

public class LocaleLanguageTagProbe {
    private static void render(String language, String region, String variant) {
        Locale locale = new Locale(language, region, variant);
        System.out.println(locale.toLanguageTag());
    }

    public static void main(String[] args) {
        System.out.println(Locale.ROOT.toLanguageTag());
        System.out.println(Locale.CANADA_FRENCH.toLanguageTag());
        System.out.println(Locale.getDefault().toLanguageTag());
        render("en", "us", "POSIX");
        render("DE", "de", "1901");
        render("aa", "419", "valID_ABC_ABCDE");
        render("en", "USA", "WIN");
        render("z", "GB", "variant");
        render("012", "US", "windows");
        render("", "", "POSIX");
        render("", "", "med_ch");
        render("", "", "med__ch");
        render("", "", "ill-formed_good");
        render("he", "IL", "");
        render("iw", "il", "");
        render("in", "id", "");
        render("ji", "", "");
        render("no", "NO", "NY");
        render("no", "NO", "ny");
        render("ja", "JP", "JP");
        render("th", "TH", "TH");
        render("ja", "JP", "jp");
        render("de", "DE", "abcdefghi_posix");
        render("de", "DE", "a_猫_win");
    }
}

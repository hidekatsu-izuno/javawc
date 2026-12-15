import java.util.IllformedLocaleException;
import java.util.Locale;

public class LocaleCaseFoldProbe {
    public static void main(String[] args) {
        for (String input : new String[] {
                "EN", "ZH-cMn-hAnt-tw", "DE-CH-1901", "EN-uS-PosIX", "es-419",
                "EN-us-u-NU-LATN-ca-GREGORY", "en-Z-ONE-A-TWO-Z-Other",
                "JA-kana-jp-x-lvariant-Oracle-JDK-Standard-Edition",
                "ja-kana-jp-X-LVARIANT-Oracle-JDK", "x-Test", "i-KLINGON",
                "sgn-be-fr", "en-gb-OED", "ZH-min-NAN", "iw-Il", "und",
                "", "-en", "e", "en-", "en--US", "en_US", "en-A", "en-A-X-val",
                "de-X", "x-", "ja-JP-日本", "en-us-abcdefghi", "fr-CA-x-abc-!",
                "en-u-nu-trad--x-test", null}) {
            try {
                System.out.println(input + " -> " + Locale.caseFoldLanguageTag(input));
            } catch (IllformedLocaleException invalid) {
                System.out.println(input + " -> " + invalid.getMessage() + " / " + invalid.getErrorIndex());
            } catch (NullPointerException missing) {
                System.out.println("null rejected");
            }
        }
    }
}

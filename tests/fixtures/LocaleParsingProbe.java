import java.util.Locale;

public class LocaleParsingProbe {
    public static void main(String[] args) {
        for (String tag : new String[] {
            "", "und", "dE-LAtN-dE-1901", "zh-cmn-Hans-CN", "en-abc-def-ghi-GB",
            "es-419", "iw-IL", "in-ID", "ji", "en-GB-oed", "i-KLINGON", "i-enochian",
            "no-nyn", "zh-min", "sgn-BE-FR", "i-default", "en-u-kn-ca-JAPANESE",
            "en-u-attr-ZZZ-attr-co-phonebk-nu-latn", "en-U-ca-buddhist-ca-japanese",
            "en-z-ZZ-a-foo-x-Last", "en-a-foo-a-bar-b-bee", "en-2-some-x-any",
            "x-a-b", "x-abc-LVARIANT-AbCd", "en-US-POSIX-x-a-lvariant-MAC-ABC",
            "ja-JP-x-lvariant-JP", "ja-JP-u-co-phonebk-x-lvariant-JP",
            "th-TH-x-lvariant-TH", "en-u-x-no", "en-US-foo-abc-verylongpart",
            "en--GB", "en_US", "en-US-💡", "x-lvariant", "en-x-lvariant-AbC-9"
        }) {
            Locale locale = Locale.forLanguageTag(tag);
            Locale clone = (Locale) locale.clone();
            System.out.println(locale.getLanguage() + "|" + locale.getScript() + "|"
                    + locale.getCountry() + "|" + locale.getVariant() + "|"
                    + locale + "|" + locale.toLanguageTag() + "|" + locale.hasExtensions()
                    + "|" + (clone != locale && clone.equals(locale)) + "|" + locale.hashCode());
        }
        System.out.println(Locale.forLanguageTag("en-u-ca-thai").equals(Locale.forLanguageTag("en-u-ca-japanese")));
        System.out.println(Locale.forLanguageTag("en-US").equals(Locale.US));
        System.out.println(Locale.forLanguageTag("ja-JP-x-lvariant-JP").equals(new Locale("ja", "JP", "JP")));
        try {
            Locale.forLanguageTag(null);
        } catch (NullPointerException e) {
            System.out.println(e.getMessage());
        }
    }
}

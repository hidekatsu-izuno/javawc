import java.util.List;
import java.util.Locale.LanguageRange;

public class LocaleRangeProbe {
    private static void parse(String header) {
        try {
            List<LanguageRange> result = LanguageRange.parse(header);
            for (LanguageRange range : result) {
                System.out.println(range.getRange() + "/" + range.getWeight() + "/" + range.toString());
            }
            result.add(new LanguageRange("*"));
            System.out.println(result.size());
        } catch (IllegalArgumentException error) {
            System.out.println(error.getMessage());
        }
    }

    private static void construct(String name, double weight) {
        try {
            LanguageRange first = new LanguageRange(name, weight);
            LanguageRange second = new LanguageRange(first.getRange(), first.getWeight());
            System.out.println(first.equals(second) + "/" + first.hashCode() + "/" + first.equals(second)
                    + "/" + second.hashCode() + "/" + first.equals(second) + "/" + first.equals(null));
        } catch (IllegalArgumentException error) {
            System.out.println(error.getMessage());
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }

    public static void main(String[] args) {
        parse("Accept-Language: fr-CA;q=.5, en-US, JA;q=1, fr-ca;q=1, *;q=0");
        parse("iw-IL, he-il;q=.3, de-DE, en-u-ca-de, *-Latn-419");
        parse("fr;q=0x1p-1,en;q=5e-1,ja,");
        // Different registry revisions, extlang handling and alias order.
        parse("ase, apc;q=0.8, dek;q=0.6, hnm;q=0.4, cmn;q=0.2");
        // JDK 8 retains suffixes for multi-valued aliases across calls.
        parse("cmn-Hans, iw-IL");
        parse("cmn-TW, iw-US");
        parse("en;q=1.01");
        parse("en;q=oops");
        parse("bad--tag");
        construct("ZH-*-Hant-419", 0.75);
        construct("*", 0);
        construct("x-", 1);
        construct("1a", 1);
        construct("en", -0.1);
        construct(null, 1);
    }
}

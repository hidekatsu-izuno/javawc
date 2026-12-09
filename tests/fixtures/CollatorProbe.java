import java.text.CollationKey;
import java.text.Collator;
import java.text.RuleBasedCollator;
import java.util.Comparator;
import java.util.Locale;

public class CollatorProbe {
    private static void verify(Locale locale) {
        String[] texts = {
            "a", "A", "å", "a\u030a", "a-b", "ab", "œ", "oe", "ß", "ss",
            "cote", "coté", "côte", "côté", "c", "č", "ch", "h", "ç", "é",
            "中", "国", "日本", "ほん", "ホン", "İ", "I", "ı", "i", "α", "β",
            "เก", "กเ", "เก่", "け", "Γ", "مصر", "إ", "ا", "😀", "😁",
            "\u0000", "\uD800", "\uDC00", "\uFFFD", "\uFB01", "fi", "2", "10"
        };
        Collator collator = Collator.getInstance(locale);
        System.out.println(collator.getStrength());
        System.out.println(collator.getDecomposition());
        System.out.println(((RuleBasedCollator) collator).getRules().hashCode() == collator.hashCode());
        long comparisons = 0;
        long keys = 0;
        for (int mode = Collator.NO_DECOMPOSITION; mode <= Collator.FULL_DECOMPOSITION; mode++) {
            collator.setDecomposition(mode);
            for (int strength = Collator.PRIMARY; strength <= Collator.IDENTICAL; strength++) {
                collator.setStrength(strength);
                for (String first : texts) {
                    for (String second : texts) {
                        comparisons = comparisons * 31 + collator.compare(first, second);
                    }
                    CollationKey key = collator.getCollationKey(first);
                    keys = keys * 31 + key.hashCode();
                    for (byte unit : key.toByteArray()) {
                        keys = keys * 31 + unit;
                    }
                }
            }
        }
        System.out.println(comparisons);
        System.out.println(keys);
    }

    public static void main(String[] args) {
        for (Locale locale : new Locale[] {Locale.ROOT, Locale.US, Locale.FRANCE, Locale.GERMANY,
                new Locale("cs", "CZ"), Locale.JAPAN, Locale.CHINA, new Locale("tr", "TR"),
                new Locale("th", "TH"), new Locale("ar", "EG"), new Locale("sv", "SE")}) {
            verify(locale);
        }

        Collator first = Collator.getInstance(Locale.US);
        Collator copy = (Collator) first.clone();
        System.out.println(first != copy && first.equals(copy));
        first.setStrength(Collator.PRIMARY);
        System.out.println(!first.equals(copy) && first.equals("a", "A"));
        Comparator<Object> comparator = first;
        System.out.println(comparator.compare("a", "z"));
        CollationKey upper = first.getCollationKey("A");
        CollationKey lower = first.getCollationKey("a");
        Comparable<CollationKey> ordered = upper;
        System.out.println(ordered.compareTo(lower));
        System.out.println(upper.equals(lower));
        System.out.println(upper.getSourceString());
        System.out.println(first.getCollationKey(null) == null);
        System.out.println(Collator.getAvailableLocales().length);
        try {
            first.setStrength(-1);
        } catch (IllegalArgumentException invalid) {
            System.out.println(invalid.getMessage());
        }
    }
}

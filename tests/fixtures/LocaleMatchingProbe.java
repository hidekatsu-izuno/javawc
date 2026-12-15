import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Locale;
import java.util.Locale.FilteringMode;
import java.util.Locale.LanguageRange;

public class LocaleMatchingProbe {
    static final List<String> TAGS = Arrays.asList("fr-CA", "de-DE", "DE-de", "de-Latn-DE",
            "de-x-DE", "de", "ja-JP", "en-GB", "en-US", "en", "zh-Hant-TW");

    static void filters(String priority) {
        List<LanguageRange> ranges = LanguageRange.parse(priority);
        System.out.println(Locale.filterTags(ranges, TAGS));
        for (FilteringMode mode : FilteringMode.values()) {
            try {
                List<String> filtered = Locale.filterTags(ranges, TAGS, FilteringMode.valueOf(mode.name()));
                filtered.add("mutable");
                System.out.println(mode.name() + "/" + filtered);
            } catch (IllegalArgumentException error) {
                System.out.println(error.getMessage());
            }
        }
    }

    static void lookup(String priority) {
        List<LanguageRange> ranges = LanguageRange.parse(priority);
        String found = Locale.lookupTag(ranges, TAGS);
        System.out.println(priority + "/" + found);
    }

    public static void main(String[] args) {
        filters("ja, de, *;q=0.5, fr;q=0");
        filters("de-*-DE, ja, en-*;q=0.4");
        filters("*-TW, en, de;q=0");
        filters("en, *;q=0");
        filters("de-DE, ja");
        lookup("*");
        lookup("en-US-u-ca-japanese");
        lookup("zh-*-TW");
        lookup("en-AU, ja-JP, en;q=0");
        lookup("fr, ja");
        lookup("de-DE, de-DE;q=0");
        lookup("ja-JP, *;q=0");
        List<Locale> locales = Arrays.asList(Locale.JAPAN, Locale.US, Locale.GERMANY,
                Locale.forLanguageTag("de-Latn-DE"), Locale.GERMANY);
        List<LanguageRange> preferences = LanguageRange.parse("de-DE, ja-JP");
        System.out.println(Locale.filter(preferences, locales));
        System.out.println(Locale.filter(preferences, locales, FilteringMode.EXTENDED_FILTERING));
        System.out.println(Locale.lookup(preferences, locales));
        List<Locale> empty = Locale.filter(Collections.<LanguageRange>emptyList(), null);
        empty.add(Locale.JAPAN);
        System.out.println(empty);
        System.out.println(Locale.lookupTag(preferences, Collections.<String>emptyList()));
        try {
            Locale.filterTags(preferences, Arrays.asList("de", null));
        } catch (NullPointerException expected) {
            System.out.println("null tag");
        }
    }
}

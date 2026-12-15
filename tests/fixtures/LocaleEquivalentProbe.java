import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale.LanguageRange;
import java.util.Map;

public class LocaleEquivalentProbe {
    private static final class Aliases extends LinkedHashMap<String, List<String>> {
        @Override
        public List<String> get(Object key) {
            System.out.println("get " + key);
            return super.get(key);
        }
    }

    private static void show(List<LanguageRange> ranges) {
        for (LanguageRange range : ranges) {
            System.out.println(range.getRange() + "/" + range.getWeight());
        }
        System.out.println("size " + ranges.size());
    }

    private static void invalid(List<LanguageRange> ranges, Map<String, List<String>> aliases) {
        try {
            show(LanguageRange.mapEquivalents(ranges, aliases));
        } catch (IllegalArgumentException error) {
            System.out.println(error.getMessage());
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }

    public static void main(String[] args) {
        LanguageRange unchanged = new LanguageRange("ENG", 0.25);
        List<LanguageRange> input = Arrays.asList(
                new LanguageRange("zh-Hant-TW", 0.75), new LanguageRange("zh-CN", 0.6),
                new LanguageRange("fr"), new LanguageRange("de"), unchanged);
        Aliases aliases = new Aliases();
        aliases.put("zh", Arrays.asList("en", "JA", "en"));
        aliases.put("ZH-HANT", Arrays.asList("yue", "ZHo"));
        aliases.put("en", Arrays.asList("fr"));
        aliases.put("de", null);
        aliases.put("fr", Collections.<String>emptyList());
        aliases.put("unused", Arrays.asList("invalid--unused"));
        List<LanguageRange> mapped = LanguageRange.mapEquivalents(input, aliases);
        show(mapped);
        System.out.println(mapped.get(mapped.size() - 1) == unchanged);
        mapped.clear();
        System.out.println(input.size());
        aliases.put("zh-hant", Arrays.asList("cmn"));
        show(LanguageRange.mapEquivalents(input, aliases));

        List<LanguageRange> copy = LanguageRange.mapEquivalents(input, null);
        System.out.println((copy != input) + "/" + (copy.get(0) == input.get(0)));
        copy.add(unchanged);
        System.out.println(copy.size());
        aliases.clear();
        show(LanguageRange.mapEquivalents(input, aliases));
        aliases.put("he", Arrays.asList("en"));
        aliases.put("iw", Arrays.asList("ja"));
        show(LanguageRange.parse("ja;q=.2, iw-IL;q=.9", aliases));
        aliases.put("zh", Arrays.asList("bad--range"));
        invalid(input, aliases);
        aliases.put("zh", Arrays.asList((String) null));
        invalid(input, aliases);
        aliases.put(null, Collections.<String>emptyList());
        invalid(input, aliases);
        List<LanguageRange> empty = LanguageRange.mapEquivalents(Collections.<LanguageRange>emptyList(), aliases);
        empty.add(unchanged);
        show(empty);
    }
}

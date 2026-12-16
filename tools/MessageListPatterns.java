// Run with JDK 25. Each row groups locales with identical list patterns.
import java.text.ListFormat;
import java.util.*;

public class MessageListPatterns {
    public static void main(String[] args) {
        Map<String, Set<String>> groups = new TreeMap<>();
        for (Locale locale : ListFormat.getAvailableLocales()) {
            String tag = locale.stripExtensions().toLanguageTag();
            var patterns = new StringJoiner("\t");
            for (var style : ListFormat.Style.values()) {
                for (var type : ListFormat.Type.values()) {
                    var format = ListFormat.getInstance(locale.stripExtensions(), type, style);
                    for (var pattern : format.getPatterns()) {
                        if (pattern.matches("(?s).*[\\t\\r\\n].*")) throw new IllegalArgumentException(pattern);
                        patterns.add(pattern);
                    }
                }
            }
            groups.computeIfAbsent(patterns.toString(), k -> new TreeSet<>()).add(tag);
        }
        groups.forEach((patterns, tags) -> System.out.println(String.join(" ", tags) + "\t" + patterns));
    }
}

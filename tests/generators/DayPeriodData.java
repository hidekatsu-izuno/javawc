import java.lang.reflect.*;
import java.nio.file.*;
import java.time.format.*;
import java.util.*;

// Read the reference runtime's intervals, including the AM/PM fallbacks
// that are only visible when parsing. Reflection is confined to generation.
public class DayPeriodData {
    static AccessibleObject open(AccessibleObject member) {
        member.setAccessible(true);
        return member;
    }
    public static void main(String[] args) throws Exception {
        Class<?> period = Class.forName("java.time.format.DateTimeFormatterBuilder$DayPeriod");
        Class<?> parser = Class.forName("java.time.format.DateTimeFormatterBuilder$DayPeriodPrinterParser");
        Method store = (Method)open(parser.getDeclaredMethod("findDayPeriodStore", Locale.class));
        Method text = (Method)open(store.getReturnType().getDeclaredMethod("getText", long.class, TextStyle.class));
        Method iterator = (Method)open(store.getReturnType().getDeclaredMethod("getTextIterator", TextStyle.class));
        Method map = (Method)open(period.getDeclaredMethod("getDayPeriodMap", Locale.class));
        Field from = (Field)open(period.getDeclaredField("from"));
        Field to = (Field)open(period.getDeclaredField("to"));
        var groups = new TreeMap<String, StringJoiner>();
        for (String row : Files.readAllLines(Path.of(args[0]))) {
            String tag = row.substring(0, row.indexOf('\t'));
            Locale locale = Locale.forLanguageTag(tag);
            Object labels = store.invoke(null, locale);
            var styles = List.of(TextStyle.SHORT, TextStyle.FULL, TextStyle.NARROW);
            var reverse = new EnumMap<TextStyle, Map<String, Long>>(TextStyle.class);
            for (var style : styles) {
                var values = new HashMap<String, Long>();
                var it = (Iterator<?>)iterator.invoke(labels, style);
                while (it != null && it.hasNext()) {
                    var pair = (Map.Entry<?,?>)it.next();
                    values.putIfAbsent((String)pair.getKey(), (Long)pair.getValue());
                }
                reverse.put(style, values);
            }
            var rules = new ArrayList<String>();
            for (var item : ((Map<?,?>)map.invoke(null, locale)).entrySet()) {
                Object key = item.getKey();
                long id = (Long)item.getValue();
                StringJoiner rule = new StringJoiner("\t");
                rule.add(from.get(key).toString()).add(to.get(key).toString());
                for (var style : styles) {
                    String label = (String)text.invoke(labels, id, style);
                    if (label.startsWith("~")) throw new IllegalArgumentException(label);
                    // Identical labels can resolve to a different period on input.
                    rule.add(reverse.get(style).getOrDefault(label, -1L) == id ? label : "~" + label);
                }
                rules.add(rule.toString());
            }
            // Sort by duration. Stable ordering preserves the JDK tie-breaker.
            rules.sort(Comparator.comparingInt(rule -> {
                String[] parts = rule.split("\t", 3);
                int delta = Integer.parseInt(parts[1]) - Integer.parseInt(parts[0]);
                return delta < 0 ? delta + 1440 : delta;
            }));
            groups.computeIfAbsent(String.join("\t", rules), k -> new StringJoiner(",")).add(tag);
        }
        var output = new ArrayList<String>();
        groups.forEach((rules,tags) -> output.add(tags + "\t" + rules));
        Files.write(Path.of(args[1]), output);
    }
}

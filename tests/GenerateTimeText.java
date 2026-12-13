import java.nio.file.*;
import java.time.*;
import java.time.chrono.*;
import java.time.format.TextStyle;
import java.util.*;

// Run with each reference JDK against the corresponding date-format-*.tsv.
public class GenerateTimeText {
    public static void main(String[] args) throws Exception {
        Map<String, List<String>> groups = new TreeMap<>();
        for (String row : Files.readAllLines(Paths.get(args[0]))) {
            String tag = row.substring(0, row.indexOf('\t'));
            Locale locale = Locale.forLanguageTag(tag);
            StringJoiner names = new StringJoiner("\t");
            for (TextStyle style : TextStyle.values()) {
                for (IsoEra era : IsoEra.values()) names.add(era.getDisplayName(style, locale));
                names.add(IsoChronology.INSTANCE.getDisplayName(style, locale));
            }
            for (TextStyle style : new TextStyle[]{TextStyle.NARROW, TextStyle.NARROW_STANDALONE}) {
                for (Month month : Month.values()) names.add(month.getDisplayName(style, locale));
                for (DayOfWeek day : DayOfWeek.values()) names.add(day.getDisplayName(style, locale));
            }
            groups.computeIfAbsent(names.toString(), k -> new ArrayList<>()).add(tag);
        }
        for (Map.Entry<String, List<String>> entry : groups.entrySet()) {
            System.out.println(String.join(",", entry.getValue()) + "\t" + entry.getKey());
        }
    }
}

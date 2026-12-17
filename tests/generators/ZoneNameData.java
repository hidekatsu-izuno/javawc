import java.io.*;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.text.DateFormatSymbols;
import java.text.ParsePosition;
import java.time.ZoneId;
import java.time.format.DateTimeFormatter;
import java.time.temporal.*;
import java.util.*;
import java.util.zip.GZIPOutputStream;

// Export the display and reverse mappings separately. An abbreviation
// can name many regions, and a locale can change which one wins.
public class ZoneNameData {
    static Field type;
    static void reverse(Writer out, DateTimeFormatter parser, Set<String> labels, String width) throws Exception {
        for (String text : labels) {
            ParsePosition pos = new ParsePosition(0);
            TemporalAccessor value = parser.parseUnresolved(text, pos);
            if (value == null || pos.getIndex() != text.length()) continue;
            String id = value.query(TemporalQueries.zoneId()).getId();
            int kind = type == null ? -1 : type.getInt(value);
            out.write(width + "\t" + text + "\t" + id + "\t" + kind + "\n");
        }
    }

    public static void main(String[] args) throws Exception {
        try {
            type = Class.forName("java.time.format.Parsed").getDeclaredField("zoneNameType");
            type.setAccessible(true);
        } catch (NoSuchFieldException olderJdk) { }
        Set<String> regions = ZoneId.getAvailableZoneIds();
        int count = 0;
        try (Writer out = new BufferedWriter(new OutputStreamWriter(
                new GZIPOutputStream(Files.newOutputStream(Paths.get(args[1]))), StandardCharsets.UTF_8))) {
            for (String line : Files.readAllLines(Paths.get(args[0]))) {
                String tag = line.substring(0, line.indexOf('\t'));
                Locale locale = Locale.forLanguageTag(tag);
                out.write("@\t" + tag + "\n");
                Set<String> full = new TreeSet<>(), shortNames = new TreeSet<>();
                for (String[] row : DateFormatSymbols.getInstance(locale).getZoneStrings()) {
                    if (!regions.contains(row[0])) continue;
                    for (int i = 1; i < row.length; i++) {
                        if (row[i] == null) row[i] = "";
                        if (!row[i].isEmpty()) (i % 2 == 1 ? full : shortNames).add(row[i]);
                    }
                    out.write("F\t" + String.join("\t", row) + "\n");
                }
                reverse(out, DateTimeFormatter.ofPattern("zzzz", locale), full, "L");
                reverse(out, DateTimeFormatter.ofPattern("z", locale), shortNames, "S");
                if (++count % 200 == 0) System.out.println(count + " " + tag);
                if (args.length > 2 && count == Integer.parseInt(args[2])) break;
            }
        }
    }
}

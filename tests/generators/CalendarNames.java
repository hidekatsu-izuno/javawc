import java.io.*;
import java.nio.file.*;
import java.util.*;

// Use the public APIs separately. Ambiguous narrow names may have no reverse map.
public class CalendarNames {
    static final int[] styles = {0, 1, 2, 3, 4, 32768, 32769, 32770, 32771, 32772};
    static final int[] fields = {Calendar.ERA, Calendar.YEAR, Calendar.MONTH,
            Calendar.DAY_OF_WEEK, Calendar.AM_PM};
    static String safe(String value) {
        if (value == null) return "";
        if (value.matches("(?s).*[|;\\t\\n\\r].*")) throw new AssertionError(value);
        return value;
    }

    static Map<String,String> names(Calendar[] calendars, Locale display) {
        Map<String,String> rows = new LinkedHashMap<>();
        for (int kind = 0; kind < calendars.length; kind++) {
            Calendar c = calendars[kind];
            for (int field : fields) {
                if (field == Calendar.YEAR && kind != 2) continue;
                int min = field == Calendar.YEAR ? 1 : c.getMinimum(field);
                int max = field == Calendar.YEAR ? 1 : c.getMaximum(field);
                for (int style : styles) {
                    if ((style & ~32768) == 3 && !System.getProperty("java.specification.version").equals("1.8")) continue;
                    StringBuilder row = new StringBuilder();
                    if ((style & ~32768) != 0) {
                        for (int i = min; i <= max; i++) {
                            c.setTimeInMillis(1593604800000L);
                            if (field == Calendar.ERA && kind == 2) {
                                c.set(Calendar.YEAR, 3);
                            }
                            c.set(field, i);
                            if (c.get(field) != i) throw new AssertionError(c);
                            row.append(i).append(':').append(safe(c.getDisplayName(field, style, display))).append('|');
                        }
                    }
                    row.append(';');
                    Map<String,Integer> reverse = c.getDisplayNames(field, style, display);
                    if (reverse != null) {
                        row.append('+');
                        new TreeMap<>(reverse).forEach((name, n) ->
                            row.append(n).append(':').append(safe(name)).append('|'));
                    }
                    rows.put(kind + ":" + field + ":" + style, row.toString());
                }
            }
        }
        return rows;
    }

    public static void main(String[] args) throws Exception {
        if (!System.getProperty("java.specification.version").equals(args[0])) throw new AssertionError();
        TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
        Calendar[] calendars = {new GregorianCalendar(Locale.US),
            Calendar.getInstance(new Locale("th", "TH")),
            Calendar.getInstance(new Locale("ja", "JP", "JP"))};
        List<String> headers = Files.readAllLines(Paths.get(args[1]));
        Set<String> parents = new HashSet<>();
        for (String row : headers) parents.add(row.split("\t", -1)[1]);
        Map<String,Map<String,String>> cache = new HashMap<>();
        PrintWriter out = new PrintWriter(new BufferedWriter(new OutputStreamWriter(System.out, "UTF-8")));
        for (String row : headers) {
            String[] ids = row.split("\t", -1);
            Map<String,String> current = names(calendars, LocaleQualifiers.display(ids[0]));
            if (parents.contains(ids[0])) cache.put(ids[0], current);
            Map<String,String> parent = ids[1].isEmpty() ? Collections.emptyMap() : cache.get(ids[1]);
            out.println("@\t" + row);
            current.forEach((key, value) -> {
                if (!value.equals(parent.get(key))) out.println("Q\t" + key + "\t" + value);
            });
        }
        out.flush();
    }
}

import java.io.*;
import java.nio.file.*;
import java.util.*;

// Capture only the provider-dependent parts of the diagnostic strings.
public class UtilDescriptions {
    static String symbols(Locale locale) {
        try (Scanner scanner = new Scanner("").useLocale(locale)) {
            String text = scanner.toString();
            return text.substring(text.indexOf("[group separator="));
        }
    }

    public static void main(String[] args) throws Exception {
        if (!System.getProperty("java.specification.version").equals(args[0])) throw new AssertionError();
        PrintWriter out = new PrintWriter(new BufferedWriter(new OutputStreamWriter(System.out, "UTF-8")));
        String[] zones = TimeZone.getAvailableIDs();
        Arrays.sort(zones);
        for (String row : Files.readAllLines(Paths.get(args[1]))) {
            String[] ids = row.split("\t", -1);
            Locale locale = LocaleQualifiers.display(ids[0]);
            out.println("@\t" + row);
            out.println("Q\tscanner\t" + symbols(locale));
            for (String number : new String[]{"latn", "arab", "arabext", "deva", "thai"}) {
                Locale variant = new Locale.Builder().setLocale(locale)
                    .setUnicodeLocaleKeyword("nu", number).build();
                out.println("Q\tscanner-" + number + "\t" + symbols(variant));
            }
            if (!ids[1].isEmpty()) continue;
            for (String id : zones) {
                TimeZone zone = TimeZone.getTimeZone(id);
                String text = zone.toString();
                String start = "sun.util.calendar.ZoneInfo[id=\"" + id + "\",offset=" + zone.getRawOffset() + ",";
                if (!text.startsWith(start)) throw new AssertionError(text);
                out.println("Q\tzone/" + id + "\t" + text.substring(start.length())
                    .replace("id=" + id + ",offset=" + zone.getRawOffset() + ",", "id={id},offset={offset},"));
            }
        }
        out.flush();
    }
}

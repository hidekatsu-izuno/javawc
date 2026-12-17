import java.time.*;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.*;

public class ProviderTextProbe extends ProviderParseProbe {
    String type;
    int eraValue(int fallback) { return era; }
    int era;
    public String getCalendarType() { return type; }
    public ChronoLocalDate date(TemporalAccessor t) { return new Date(LocalDate.from(t)); }
    public ChronoLocalDate resolveDate(Map<TemporalField,Long> m, ResolverStyle style) {
        System.out.print(" " + m.get(ChronoField.ERA) + "/" + m.get(ChronoField.MONTH_OF_YEAR));
        return null;
    }
    public static void main(String[] args) {
        ProviderTextProbe c = new ProviderTextProbe();
        if (args.length != 0) {
            LocalDate date = LocalDate.of(2024, 4, 1);
            for (String tag : args) {
                Locale locale = Locale.forLanguageTag(tag);
                StringBuilder row = new StringBuilder(tag);
                for (String type : new String[]{"japanese", "islamic"}) {
                    c.type = type;
                    for (String pattern : new String[]{"G", "GGGG", "GGGGG"}) {
                        DateTimeFormatter f = DateTimeFormatter.ofPattern(pattern, locale).withChronology(c);
                        row.append('\t').append(f.format(date));
                    }
                }
                System.out.println(row);
            }
            return;
        }
        for (String type : new String[]{"gregory", "custom", "roc", "buddhist", "japanese", "islamic", "islamic-umalqura", null}) {
            c.type = type;
            for (String pattern : new String[]{"G MMM", "GGGG MMMM", "GGGGG MMMMM"}) {
                System.out.print(type + " " + pattern);
                DateTimeFormatter f = DateTimeFormatter.ofPattern(pattern, Locale.US).withChronology(c);
                for (int era : new int[]{0, 1, 2, 5, 6}) {
                    c.era = era;
                    try {
                        String s = f.format(LocalDate.of(2024, 4, 1));
                        System.out.print(" [" + s + "]");
                        f.parse(s);
                    } catch (DateTimeParseException e) {
                        System.out.print(" !" + e.getErrorIndex());
                    } catch (RuntimeException e) {
                        System.out.print(" " + e);
                    }
                }
                System.out.println();
            }
        }
    }
}

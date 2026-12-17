import java.time.*;
import java.time.format.*;
import java.time.temporal.ChronoField;
import java.util.*;

public class DayPeriodProbe {
    static void parse(DateTimeFormatter fmt, String text) {
        try {
            java.time.temporal.TemporalAccessor t = fmt.parse(text);
            System.out.println(text + " -> " + (t.isSupported(ChronoField.HOUR_OF_DAY)
                ? LocalTime.from(t).toString() : "partial"));
        } catch (DateTimeParseException e) {
            System.out.println(text + " rejected " + e.getErrorIndex());
        }
    }

    public static void main(String[] args) {
        for (String pattern : new String[]{"B","BB","BBB","BBBB","BBBBB","BBBBBB","'B'"}) {
            try {
                DateTimeFormatter fmt = new DateTimeFormatterBuilder().appendPattern(pattern).toFormatter(Locale.US);
                System.out.println(fmt.format(LocalTime.NOON));
            } catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        }
        try { DateTimeFormatter.ofPattern("B"); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); return; }
        for (String tag : new String[]{"en-US", "ja-JP", "fr-FR", "de-DE", "zh-CN", "ar-EG", "fi-FI", "hi-IN"}) {
            Locale locale = Locale.forLanguageTag(tag);
            for (String pattern : new String[]{"B","BBBB","BBBBB"}) {
                System.out.println(tag + " " + pattern);
                DateTimeFormatter period = DateTimeFormatter.ofPattern(pattern, locale);
                DateTimeFormatter hour = DateTimeFormatter.ofPattern("h:mm " + pattern, locale);
                String previous = "";
                for (int h = 0; h < 24; h++) {
                    for (int m : new int[]{0, 1, 30, 59}) {
                        LocalTime time = LocalTime.of(h,m);
                        String name = period.format(time);
                        if (!previous.equals(name)) {
                            System.out.println(time + " " + name);
                            parse(period, name);
                            parse(hour, hour.format(time));
                            previous = name;
                        }
                    }
                }
            }
        }
        DateTimeFormatter period = DateTimeFormatter.ofPattern("B", Locale.US);
        parse(period.withResolverStyle(ResolverStyle.STRICT), "noon");
        parse(new DateTimeFormatterBuilder().parseCaseInsensitive().appendPattern("B").toFormatter(Locale.US), "NOON");
        DateTimeFormatter clock = DateTimeFormatter.ofPattern("HH:mm B", Locale.US);
        for (ResolverStyle style : ResolverStyle.values()) {
            parse(clock.withResolverStyle(style), "12:00 noon");
            parse(clock.withResolverStyle(style), "12:01 noon");
            parse(clock.withResolverStyle(style), "01:00 at night");
            parse(clock.withResolverStyle(style), "11:00 in the evening");
        }
        System.out.println(period.withLocale(Locale.JAPAN).format(LocalTime.NOON));
        System.out.println(DateTimeFormatter.ofPattern("uuuu[ B]", Locale.US).format(LocalDate.of(2024,1,1)));
    }
}

import java.time.LocalTime;
import java.time.ZonedDateTime;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeFormatterBuilder;
import java.time.format.DateTimeParseException;
import java.time.temporal.ChronoField;
import java.time.temporal.TemporalAccessor;
import java.time.temporal.TemporalQueries;
import java.util.Locale;

public final class DateTimeClockPatternProbe {
    private static void parse(String pattern, String... values) {
        DateTimeFormatter formatter = DateTimeFormatter.ofPattern(pattern, Locale.US);
        for (String value : values) {
            try {
                TemporalAccessor parsed = formatter.parse(value);
                StringBuilder result = new StringBuilder();
                result.append(parsed.query(TemporalQueries.localDate())).append(':')
                    .append(parsed.query(TemporalQueries.localTime())).append(':');
                for (ChronoField field : new ChronoField[] {
                    ChronoField.HOUR_OF_DAY, ChronoField.AMPM_OF_DAY, ChronoField.HOUR_OF_AMPM
                }) {
                    if (parsed.isSupported(field)) result.append(field).append('=').append(parsed.getLong(field)).append(',');
                }
                System.out.println(pattern + "::" + value + "=" + result);
            } catch (DateTimeParseException error) {
                System.out.println(pattern + "::" + value + "=" + error.getErrorIndex() + ":" + error.getMessage());
            }
        }
    }

    public static void main(String[] args) {
        DateTimeFormatter format = DateTimeFormatter.ofPattern("HH kk hh KK a", Locale.US);
        for (int h : new int[] {0, 1, 11, 12, 13, 23}) {
            System.out.println("format=" + format.format(LocalTime.of(h, 30)));
        }
        DateTimeFormatter japan = DateTimeFormatter.ofPattern("a h:mm", Locale.JAPAN);
        String text = japan.format(LocalTime.of(14, 5));
        System.out.println("locale=" + text + ":" + LocalTime.from(japan.parse(text)));
        DateTimeFormatter insensitive = new DateTimeFormatterBuilder().parseCaseInsensitive()
            .appendPattern("h:mm a").toFormatter(Locale.US);
        System.out.println("case=" + LocalTime.from(insensitive.parse("6:05 pM")));

        parse("h a", "0 AM", "1 AM", "12 PM", "12 AM", "13 PM", "+1 AM");
        parse("K a", "0 AM", "11 PM", "12 AM");
        parse("k", "0", "24", "25");
        parse("h", "12");
        parse("a", "AM", "PM");
        parse("H a", "14 PM", "14 AM", "24 AM", "24 PM");
        parse("H K", "13 1", "13 5", "13 12");
        parse("H k", "0 24", "23 24");
        parse("uuuu-MM-dd k:mm", "2020-01-01 24:00", "2020-01-01 24:30");
        parse("uuuu-MM-dd H:mm", "2020-01-01 24:00");
        DateTimeFormatter zoned = DateTimeFormatter.ofPattern("uuuu-MM-dd h:mm a VV", Locale.US);
        System.out.println("zoned=" + ZonedDateTime.parse("2012-02-03 12:34 AM UTC", zoned));
        try {
            DateTimeFormatter.ofPattern("aa", Locale.US);
        } catch (IllegalArgumentException error) {
            System.out.println("width=" + error.getMessage());
        }
    }
}

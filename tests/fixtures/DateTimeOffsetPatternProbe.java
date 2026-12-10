import java.time.DateTimeException;
import java.time.LocalDateTime;
import java.time.OffsetDateTime;
import java.time.ZoneOffset;
import java.time.ZonedDateTime;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeFormatterBuilder;
import java.time.format.DateTimeParseException;
import java.time.temporal.ChronoField;
import java.time.temporal.TemporalAccessor;
import java.time.temporal.TemporalQueries;
import java.util.Locale;

public final class DateTimeOffsetPatternProbe {
    private static void offset(DateTimeFormatter formatter, String text) {
        try {
            long seconds = formatter.parse(text).getLong(ChronoField.OFFSET_SECONDS);
            System.out.println(text + "=" + seconds);
        } catch (DateTimeParseException e) {
            System.out.println(text + "=error@" + e.getErrorIndex());
        }
    }

    public static void main(String[] args) {
        ZoneOffset sign = ZoneOffset.ofTotalSeconds(-18_429);
        ZoneOffset seconds = ZoneOffset.ofTotalSeconds(30);
        String[] patterns = {"X", "XX", "XXX", "XXXX", "XXXXX", "x", "xx", "xxx", "xxxx", "xxxxx",
            "Z", "ZZ", "ZZZ", "ZZZZ", "ZZZZZ"};
        for (String pattern : patterns) {
            DateTimeFormatter formatter = DateTimeFormatter.ofPattern(pattern, Locale.US);
            System.out.println(pattern + "=" + formatter.format(ZoneOffset.UTC)
                + ":" + formatter.format(sign) + ":" + formatter.format(seconds));
        }
        offset(DateTimeFormatter.ofPattern("X"), "+0015");
        offset(DateTimeFormatter.ofPattern("x"), "+0015");
        offset(DateTimeFormatter.ofPattern("XXX"), "+01:02:03");
        offset(DateTimeFormatter.ofPattern("XX"), "+12:67");
        offset(DateTimeFormatter.ofPattern("XXX"), "+24:00");
        offset(DateTimeFormatter.ofPattern("XXXXX"), "+19:00");
        offset(DateTimeFormatter.ofPattern("ZZZZ"), "GMT+01:00:60");
        DateTimeFormatter localized = new DateTimeFormatterBuilder().parseCaseInsensitive()
            .appendPattern("ZZZZ").toFormatter(Locale.FRANCE);
        String zero = localized.format(ZoneOffset.UTC);
        System.out.println("localized=" + zero + ":" + localized.format(sign));
        offset(localized, zero.toLowerCase(Locale.ROOT) + "-05:07:09");
        DateTimeFormatter arabic = DateTimeFormatter.ofPattern("ZZZZ", new Locale("ar"));
        String arabicZero = arabic.format(ZoneOffset.UTC);
        System.out.println("localized-ar=" + arabicZero + ":" + arabic.format(sign));
        offset(arabic, arabicZero + "-05:07:09");

        DateTimeFormatter dateTime = DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm:ss XXX", Locale.US);
        TemporalAccessor parsed = dateTime.parse("2024-01-01 00:00:00 +05:30");
        System.out.println("parsed=" + parsed.getLong(ChronoField.OFFSET_SECONDS)
            + ":" + parsed.getLong(ChronoField.INSTANT_SECONDS) + ":" + parsed.query(TemporalQueries.zoneId())
            + ":" + OffsetDateTime.from(parsed));
        System.out.println("zoned=" + ZonedDateTime.parse("2024-01-01 00:00:00 +05:30", dateTime));
        System.out.println("formatted=" + dateTime.format(OffsetDateTime.from(parsed)));
        try {
            dateTime.parse("2024-01-01 00:00:00 +19:00");
        } catch (DateTimeParseException e) {
            System.out.println("invalid-resolved=" + e.getErrorIndex() + ":" + e.getMessage());
        }
        try {
            dateTime.format(LocalDateTime.of(2024, 1, 1, 0, 0));
        } catch (DateTimeException e) {
            System.out.println("unavailable=" + e.getClass().getName() + ":" + e.getMessage());
        }
    }
}

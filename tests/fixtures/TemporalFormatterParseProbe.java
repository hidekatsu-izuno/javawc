import java.time.Instant;
import java.time.OffsetDateTime;
import java.time.ZoneId;
import java.time.ZoneOffset;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeParseException;
import java.time.temporal.ChronoField;
import java.time.temporal.TemporalAccessor;
import java.time.temporal.TemporalQueries;
import java.time.temporal.UnsupportedTemporalTypeException;
import java.util.Locale;

public final class TemporalFormatterParseProbe {
    private static void inspect(DateTimeFormatter formatter, CharSequence input) {
        TemporalAccessor parsed = formatter.parse(input);
        System.out.println(parsed.query(TemporalQueries.localDate()) + ":" +
                parsed.query(TemporalQueries.localTime()) + ":" +
                parsed.query(TemporalQueries.zoneId()) + ":" +
                parsed.query(TemporalQueries.offset()) + ":" +
                parsed.query(TemporalQueries.zone()));
        for (ChronoField field : new ChronoField[] {
                ChronoField.YEAR, ChronoField.MONTH_OF_YEAR,
                ChronoField.EPOCH_DAY, ChronoField.NANO_OF_DAY,
                ChronoField.INSTANT_SECONDS, ChronoField.OFFSET_SECONDS
        }) {
            if (parsed.isSupported(field)) {
                System.out.println(field + "=" + parsed.getLong(field));
            }
        }
        System.out.println("null field:" + parsed.isSupported(null));
    }

    public static void main(String[] args) {
        inspect(DateTimeFormatter.ofPattern("uuuu-MM-dd", Locale.US), new StringBuilder("2024-02-31"));
        inspect(DateTimeFormatter.ofPattern("HH:mm", Locale.US), "24:00");
        inspect(DateTimeFormatter.ofPattern("uuuu/MM", Locale.US), "2024/02");
        inspect(DateTimeFormatter.ISO_LOCAL_DATE, "1970-01-01");
        inspect(DateTimeFormatter.ISO_LOCAL_TIME, "23:59:41.1234");
        inspect(DateTimeFormatter.ISO_LOCAL_DATE_TIME, "1969-12-31T23:59:59.5");
        inspect(DateTimeFormatter.ISO_OFFSET_DATE_TIME, "2024-10-27T02:45:00+01:00");
        inspect(DateTimeFormatter.ISO_ZONED_DATE_TIME, "2024-10-27T02:45:00+01:00[Europe/Paris]");
        inspect(DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm", Locale.US)
                .withZone(ZoneId.of("Europe/Paris")), "2024-03-31 02:30");
        System.out.println(TemporalQueries.localDate() == TemporalQueries.localDate());
        System.out.println(DateTimeFormatter.ISO_LOCAL_DATE.parse("2024-02-29", TemporalQueries.localDate()));
        TemporalAccessor stamp = DateTimeFormatter.ISO_OFFSET_DATE_TIME.parse("1969-12-31T23:30:00.125+01:00");
        System.out.println(OffsetDateTime.from(stamp));
        Instant instant = Instant.from(stamp);
        System.out.println(instant + ":" + (Instant.from(instant) == instant));
        System.out.println(instant.atOffset(ZoneOffset.ofTotalSeconds(-14_400)));
        try {
            DateTimeFormatter.ISO_LOCAL_DATE.parse("2024-02-29!trailing");
        } catch (DateTimeParseException expected) {
            System.out.println(expected.getErrorIndex() + ":" + expected.getParsedString() + ":" + expected.getMessage());
        }
        try {
            DateTimeFormatter.ISO_LOCAL_DATE.parse("2023-02-29");
        } catch (DateTimeParseException expected) {
            System.out.println(expected.getErrorIndex() + ":" + expected.getMessage());
        }
        try {
            DateTimeFormatter.ISO_LOCAL_TIME.parse("00:00").getLong(ChronoField.MONTH_OF_YEAR);
        } catch (UnsupportedTemporalTypeException expected) {
            System.out.println(expected.getMessage());
        }
    }
}

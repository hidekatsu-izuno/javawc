import java.time.*;
import java.time.format.*;
import java.time.temporal.*;

public class OptionalOffsetProbe {
    private static void check(DateTimeFormatter f, String text) {
        try {
            TemporalAccessor result = f.parse(text);
            System.out.println(result.query(TemporalQueries.localDate()));
            System.out.println(result.query(TemporalQueries.localTime()));
            System.out.println(result.query(TemporalQueries.offset()));
            System.out.println(result.query(TemporalQueries.zoneId()));
        } catch (DateTimeParseException ex) {
            System.out.println(ex.getErrorIndex());
        }
    }
    public static void main(String[] args) {
        LocalDateTime local = LocalDateTime.of(2024, 2, 29, 12, 30);
        OffsetDateTime offset = OffsetDateTime.parse("2024-02-29T12:30:00-03:30");
        ZonedDateTime zoned = local.atZone(ZoneId.of("Asia/Tokyo"));
        DateTimeFormatter date = DateTimeFormatter.ISO_DATE;
        DateTimeFormatter time = DateTimeFormatter.ISO_TIME;
        DateTimeFormatter both = DateTimeFormatter.ISO_DATE_TIME;
        System.out.println(date.format(local.toLocalDate()));
        System.out.println(time.format(local.toLocalTime()));
        System.out.println(time.getChronology() == null);
        for (TemporalAccessor value : new TemporalAccessor[]{local, offset, zoned}) {
            System.out.println(date.format(value));
            System.out.println(time.format(value));
            System.out.println(both.format(value));
            check(date, date.format(value));
            check(time, time.format(value));
            check(both, both.format(value));
        }
        System.out.println(DateTimeFormatter.ISO_OFFSET_DATE.format(offset));
        check(DateTimeFormatter.ISO_OFFSET_DATE, "2024-02-29");
        check(date, "2024-02-29Z");
        check(time, "11:23+02");
        check(both, "2024-02-29T11:23+02");
        check(both, "2024-02-29T11:23[Asia/Tokyo]");
        DateTimeFormatter builder = new DateTimeFormatterBuilder().append(both).toFormatter();
        System.out.println(builder.format(local));
        System.out.println(builder.format(zoned));
        check(builder, builder.format(zoned));
    }
}

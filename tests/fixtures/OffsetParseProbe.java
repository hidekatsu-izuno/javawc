import java.time.OffsetDateTime;
import java.time.OffsetTime;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeParseException;
import java.time.temporal.ChronoField;

public class OffsetParseProbe {
    public static void main(String[] args) {
        OffsetDateTime dt = OffsetDateTime.parse(new StringBuilder("2024-02-29T23:59:01.000000001-03:30"));
        System.out.println(dt);
        System.out.println(dt.toInstant());
        System.out.println(OffsetDateTime.parse("2024/01/23 10:30 +05:45",
                DateTimeFormatter.ofPattern("uuuu/MM/dd HH:mm XXX")));
        DateTimeFormatter iso = DateTimeFormatter.ISO_OFFSET_TIME;
        System.out.println(iso.getChronology() == null);
        System.out.println(iso.parse("12:00Z").isSupported(ChronoField.EPOCH_DAY));
        DateTimeFormatter composed = new java.time.format.DateTimeFormatterBuilder().append(iso).toFormatter();
        System.out.println(OffsetTime.parse("23:59:03+04:30", composed));
        try { OffsetTime.parse("14:30+09", composed); throw new AssertionError(); }
        catch (DateTimeParseException ex) { System.out.println(ex.getErrorIndex()); }
        for (String input : new String[]{"01:23Z", "11:01:02.123400-02:30", "14:00+09:00:30",
                "12:00+09", "25:00Z", "11:11", "00:00Zx"}) {
            try {
                OffsetTime time = OffsetTime.parse(input);
                System.out.println(time);
                System.out.println(iso.format(time));
                System.out.println(OffsetTime.from(time) == time);
            } catch (DateTimeParseException ex) {
                System.out.println(ex.getParsedString());
                System.out.println(ex.getErrorIndex());
            }
        }
        System.out.println(OffsetTime.parse("15.30 -04:00", DateTimeFormatter.ofPattern("HH.mm XXX")));
        try { OffsetDateTime.parse("2021-02-29T23:59Z"); throw new AssertionError(); }
        catch (DateTimeParseException ex) { System.out.println(ex.getErrorIndex()); }
    }
}

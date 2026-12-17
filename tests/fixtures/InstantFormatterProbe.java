import java.time.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.Locale;

public class InstantFormatterProbe {
    static void parse(DateTimeFormatter f, String text) {
        try {
            TemporalAccessor parsed = f.parse(text);
            System.out.println(Instant.from(parsed) + "/" + parsed.query(DateTimeFormatter.parsedLeapSecond())
                    + "/" + parsed.query(DateTimeFormatter.parsedExcessDays()) + "/" + f.format(parsed));
        } catch (DateTimeParseException ex) {
            System.out.println("invalid " + ex.getErrorIndex());
        }
    }
    public static void main(String[] args) {
        DateTimeFormatter iso = DateTimeFormatter.ISO_INSTANT;
        System.out.println(iso.getResolverStyle() + "/" + iso.getZone() + "/" + iso.getChronology());
        Instant sample = Instant.ofEpochSecond(-1, 123450000);
        for (Instant value : new Instant[]{Instant.MIN, Instant.MAX, Instant.EPOCH, sample,
                Instant.ofEpochSecond(1, 100000000), Instant.ofEpochSecond(1, 1)}) {
            String text = iso.format(value);
            System.out.println(text);
            parse(iso, text);
        }
        System.out.println(iso.format(sample.atOffset(ZoneOffset.ofHours(9))));
        System.out.println(iso.format(sample.atZone(ZoneId.of("Europe/Paris"))));
        for (String text : new String[]{"2016-12-31T23:59:60.5Z", "2020-02-29t24:00:00z",
                "2020-01-01T00:00:00+01:00", "2020-02-30T00:00:00Z", "2020-01-01T00:00Z",
                "2020-01-01T00:00:00.1234567890Z"}) parse(iso, text);
        try { iso.format(LocalDate.ofEpochDay(0)); }
        catch (DateTimeException ex) { System.out.println(ex.getClass().getName() + "/" + ex.getMessage()); }
        for (int digits = -2; digits <= 9; digits++) {
            DateTimeFormatterBuilder b = new DateTimeFormatterBuilder().appendLiteral('[');
            if (digits == -2) b.appendInstant(); else b.appendInstant(digits);
            DateTimeFormatter f = b.appendLiteral(']').toFormatter(Locale.ROOT);
            System.out.println(f.format(Instant.EPOCH));
            String text = f.format(sample);
            System.out.println(text);
            parse(f, text);
            parse(f, "[1970-01-01T00:00:00.1Z]");
            if (digits > 0) {
                String shortFraction = "123456789".substring(0, digits - 1);
                parse(f, "[1970-01-01T00:00:00." + shortFraction + "Z]");
            }
            parse(f, "[1970-01-01t00:00:00z]");
        }
        for (int digits : new int[]{-2, 10}) {
            try { new DateTimeFormatterBuilder().appendInstant(digits); throw new AssertionError(); }
            catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        }
        for (ResolverStyle style : ResolverStyle.values()) {
            DateTimeFormatter f = DateTimeFormatter.ofPattern("HH:mm").withResolverStyle(style);
            for (String text : new String[]{"00:00", "24:00", "49:30"}) {
                try { System.out.println(f.parse(text, DateTimeFormatter.parsedExcessDays())); }
                catch (DateTimeParseException ex) { System.out.println("invalid"); }
            }
        }
        System.out.println(iso.parse("2016-12-31T23:59:60Z", DateTimeFormatter.parsedLeapSecond()));
        System.out.println(DateTimeFormatter.parsedLeapSecond().queryFrom(sample));
        System.out.println(DateTimeFormatter.parsedExcessDays().queryFrom(sample));
    }
}

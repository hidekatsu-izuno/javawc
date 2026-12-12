import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.ZonedDateTime;
import java.time.ZoneId;
import java.time.chrono.IsoChronology;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeFormatterBuilder;
import java.time.format.DateTimeParseException;
import java.time.format.ResolverStyle;
import java.util.Locale;

public class ResolverStyleProbe {
    private static void date(DateTimeFormatter f, String value) {
        try { System.out.println(LocalDate.parse(value, f)); }
        catch (DateTimeParseException e) { System.out.println(e.getErrorIndex()); }
    }

    public static void main(String[] args) {
        DateTimeFormatter base = DateTimeFormatter.ofPattern("uuuu-MM-dd", Locale.US);
        System.out.println(base.getResolverStyle());
        System.out.println(DateTimeFormatter.ISO_LOCAL_DATE.getResolverStyle());
        System.out.println(DateTimeFormatter.RFC_1123_DATE_TIME.getResolverStyle());
        System.out.println(new DateTimeFormatterBuilder().appendPattern("HH:mm").toFormatter().getResolverStyle());
        for (ResolverStyle style : ResolverStyle.values()) {
            DateTimeFormatter f = base.withResolverStyle(style);
            System.out.println(ResolverStyle.valueOf(style.name()) == style);
            System.out.println(f.withResolverStyle(style) == f);
            System.out.println(f.withLocale(Locale.FRANCE).withChronology(IsoChronology.INSTANCE)
                    .withZone(ZoneId.of("Asia/Tokyo")).getResolverStyle());
            for (String text : new String[]{"2023-02-29", "2024-02-29", "2023-04-31", "2023-13-01", "2023-00-00"}) {
                date(f, text);
                date(DateTimeFormatter.ISO_LOCAL_DATE.withResolverStyle(style), text);
            }
            date(DateTimeFormatter.ofPattern("yyyy-MM-dd").withResolverStyle(style), "2024-02-29");
            DateTimeFormatter clock = DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm").withResolverStyle(style);
            for (String text : new String[]{"2023-12-31 24:00", "2023-12-31 48:65"}) {
                try { System.out.println(LocalDateTime.parse(text, clock)); }
                catch (DateTimeParseException e) { System.out.println(e.getErrorIndex()); }
                try { System.out.println(ZonedDateTime.parse(text, clock.withZone(ZoneId.of("Asia/Tokyo")))); }
                catch (DateTimeParseException e) { System.out.println(e.getErrorIndex()); }
            }
        }
        System.out.println(base.getResolverStyle());
        try { base.withResolverStyle(null); throw new AssertionError(); }
        catch (NullPointerException e) { System.out.println(e.getClass().getSimpleName()); }
    }
}

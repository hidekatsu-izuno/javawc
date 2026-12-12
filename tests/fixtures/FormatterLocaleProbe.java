import java.time.Instant;
import java.time.ZoneId;
import java.time.ZonedDateTime;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeFormatterBuilder;
import java.util.Locale;

public class FormatterLocaleProbe {
    public static void main(String[] args) {
        Instant instant = Instant.parse("2024-02-29T23:45:06Z");
        ZoneId zone = ZoneId.of("Asia/Tokyo");
        DateTimeFormatter english = DateTimeFormatter.ofPattern("EEEE dd MMMM uuuu HH:mm:ss", Locale.US)
                .withZone(zone);
        DateTimeFormatter french = english.withLocale(Locale.FRANCE);
        System.out.println(english.withLocale(Locale.forLanguageTag("en-US")) == english);
        System.out.println(english.getLocale().equals(Locale.US));
        System.out.println(french.getLocale().equals(Locale.FRANCE));
        System.out.println(french.getZone().equals(zone));
        System.out.println(french.format(instant));
        System.out.println(english.format(instant));
        System.out.println(ZonedDateTime.parse(french.format(instant), french).toInstant());
        DateTimeFormatter built = new DateTimeFormatterBuilder().appendPattern("dd MMMM uuuu HH:mm:ss")
                .toFormatter(Locale.FRANCE).withLocale(Locale.GERMANY).withZone(zone);
        System.out.println(built.format(instant));
        System.out.println(ZonedDateTime.parse(built.format(instant), built).toInstant());
        System.out.println(DateTimeFormatter.ISO_LOCAL_DATE.withLocale(Locale.JAPAN).format(java.time.LocalDate.of(2024, 2, 29)));
        try { french.withLocale(null); throw new AssertionError(); }
        catch (NullPointerException ex) { System.out.println(ex.getClass().getSimpleName()); }
    }
}

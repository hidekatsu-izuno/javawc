import java.time.LocalDate;
import java.time.ZoneId;
import java.time.chrono.ChronoLocalDate;
import java.time.chrono.Chronology;
import java.time.chrono.IsoChronology;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeFormatterBuilder;
import java.util.Locale;

public class FormatterChronologyProbe {
    public static void main(String[] args) {
        DateTimeFormatter iso = DateTimeFormatter.ISO_LOCAL_DATE;
        Chronology chronology = iso.getChronology();
        System.out.println(chronology == IsoChronology.INSTANCE);
        System.out.println(chronology.getId());
        System.out.println(chronology.getCalendarType());
        System.out.println(chronology.isLeapYear(1900));
        System.out.println(chronology.isLeapYear(2000));
        LocalDate date = LocalDate.of(2024, 2, 29);
        ChronoLocalDate temporal = date;
        System.out.println(temporal.getChronology() == chronology);
        System.out.println(date.getChronology() == chronology);
        java.time.LocalDateTime local = java.time.LocalDateTime.of(2024, 2, 29, 12, 0);
        System.out.println(local.getChronology() == chronology);
        System.out.println(local.atZone(ZoneId.of("Asia/Tokyo")).getChronology() == chronology);
        System.out.println(DateTimeFormatter.ISO_LOCAL_TIME.getChronology() == null);
        System.out.println(DateTimeFormatter.RFC_1123_DATE_TIME.getChronology() == chronology);
        System.out.println(iso.withChronology(chronology) == iso);
        DateTimeFormatter base = new DateTimeFormatterBuilder().appendPattern("dd MMMM uuuu")
                .toFormatter(Locale.US);
        DateTimeFormatter localized = base.withChronology(chronology)
                .withLocale(Locale.FRANCE).withZone(ZoneId.of("Asia/Tokyo"));
        System.out.println(base.getChronology() == null);
        System.out.println(localized.getChronology() == chronology);
        System.out.println(localized.format(date));
        DateTimeFormatter cleared = localized.withChronology(null);
        System.out.println(cleared.getChronology() == null);
        System.out.println(cleared.withChronology(null) == cleared);
        System.out.println(cleared.getZone().getId());
        System.out.println(cleared.format(date));
    }
}

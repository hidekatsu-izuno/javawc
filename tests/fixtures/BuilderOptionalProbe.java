import java.time.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.Locale;

public class BuilderOptionalProbe {
    public static void main(String[] args) {
        LocalDate date = LocalDate.of(2024,3,1);
        LocalDateTime stamp = date.atTime(3,4,5);
        DateTimeFormatterBuilder b = new DateTimeFormatterBuilder().appendPattern("uuuu");
        System.out.println(b == b.optionalStart());
        b.appendPattern("-MM").optionalStart().appendLiteral('-').appendValue(ChronoField.DAY_OF_MONTH,2);
        System.out.println(b == b.optionalEnd());
        DateTimeFormatter first = b.toFormatter(Locale.US);
        try { b.optionalEnd(); }
        catch (IllegalStateException e) { System.out.println(e); }
        try { b.appendOptional(null); }
        catch (NullPointerException e) { System.out.println(e); }
        DateTimeFormatter child = DateTimeFormatter.ofPattern("'T'HH:mm[:ss][XXX]", Locale.US);
        System.out.println(b == b.appendOptional(child));
        DateTimeFormatter second = b.toFormatter();
        System.out.println(first.format(stamp));
        System.out.println(second.format(date));
        System.out.println(second.format(stamp));
        System.out.println(second.format(stamp.atOffset(ZoneOffset.ofHours(3))));
        System.out.println(LocalDate.parse("2024-03-01",second));
        System.out.println(LocalDateTime.parse("2024-03-01T03:04",second));
        DateTimeFormatter mixed = new DateTimeFormatterBuilder().appendPattern("uuuu[")
            .appendLiteral(' ').appendOptional(DateTimeFormatter.ISO_LOCAL_TIME)
            .appendPattern("XXX]").optionalStart().optionalEnd().appendLiteral('!').toFormatter();
        System.out.println(mixed.format(stamp));
        System.out.println(mixed.format(stamp.atOffset(ZoneOffset.UTC)));
        DateTimeFormatter iso = new DateTimeFormatterBuilder().appendOptional(DateTimeFormatter.ISO_LOCAL_DATE)
            .appendOptional(DateTimeFormatter.ISO_LOCAL_TIME).toFormatter();
        System.out.println(iso.format(date));
        System.out.println(iso.format(LocalTime.of(12,34)));
        DateTimeFormatter fixed = new DateTimeFormatterBuilder().optionalStart()
            .appendValue(ChronoField.YEAR,2).optionalEnd().toFormatter();
        try { System.out.println(fixed.format(date)); }
        catch (DateTimeException ex) { System.out.println(ex.getMessage()); }
    }
}

import java.time.*;
import java.time.chrono.JapaneseDate;
import java.time.format.ResolverStyle;
import java.time.temporal.*;
import java.util.*;

public class JulianFieldProbe {
    static void resolve(TemporalField field, TemporalAccessor base, long value, ResolverStyle style) {
        Map<TemporalField, Long> fields = new HashMap<>();
        fields.put(field, value);
        try {
            TemporalAccessor resolved = field.resolve(fields, base, style);
            System.out.println(resolved + "/" + resolved.getLong(ChronoField.EPOCH_DAY));
        } catch (ArithmeticException | DateTimeException ex) {
            System.out.println(ex.getClass().getName());
        }
        System.out.println(fields.isEmpty());
    }
    public static void main(String[] args) {
        LocalDate date = LocalDate.of(2024, 2, 29);
        LocalDateTime time = date.atTime(13, 20);
        for (TemporalField f : new TemporalField[]{JulianFields.JULIAN_DAY,
                JulianFields.MODIFIED_JULIAN_DAY, JulianFields.RATA_DIE}) {
            System.out.println(f + "/" + f.getDisplayName(Locale.JAPAN));
            System.out.println(f.getBaseUnit() + "/" + f.getRangeUnit());
            System.out.println(f.isDateBased() + "/" + f.isTimeBased());
            System.out.println(f.range());
            System.out.println(date.range(f));
            System.out.println(f.isSupportedBy(LocalTime.NOON));
            for (LocalDate d : new LocalDate[]{LocalDate.MIN, LocalDate.ofEpochDay(0), date, LocalDate.MAX}) {
                System.out.println(d.getLong(f));
                System.out.println(date.with(f, f.getFrom(d)));
            }
            System.out.println(time.with(f, time.getLong(f) + 1));
            try { f.rangeRefinedBy(LocalTime.NOON); throw new AssertionError(); }
            catch (DateTimeException e) { System.out.println(e.getMessage()); }
            try { f.adjustInto(date, Long.MAX_VALUE); throw new AssertionError(); }
            catch (DateTimeException e) { System.out.println(e.getMessage()); }
            for (ResolverStyle style : ResolverStyle.values()) {
                resolve(f, date, f.getFrom(date), style);
                resolve(f, JapaneseDate.from(date), f.getFrom(date), style);
                resolve(f, date, Long.MIN_VALUE, style);
            }
        }
    }
}

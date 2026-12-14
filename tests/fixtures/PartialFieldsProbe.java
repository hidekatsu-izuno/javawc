import java.time.*;
import java.time.temporal.*;
import java.time.format.*;

public class PartialFieldsProbe {
    static void fields(TemporalAccessor value) {
        System.out.println(value);
        for (ChronoField field : ChronoField.values()) {
            if (value.isSupported(field)) {
                System.out.print(field + " " + value.getLong(field) + " " + value.range(field) + " ");
                try { System.out.println(value.get(field)); }
                catch (DateTimeException e) { System.out.println(e); }
            }
        }
        for (ChronoField field : new ChronoField[] {ChronoField.DAY_OF_YEAR, ChronoField.INSTANT_SECONDS}) {
            try { System.out.println(value.get(field)); }
            catch (DateTimeException e) { System.out.println(e); }
            try { System.out.println(value.getLong(field)); }
            catch (DateTimeException e) { System.out.println(e); }
            try { System.out.println(value.range(field)); }
            catch (DateTimeException e) { System.out.println(e); }
        }
        System.out.println(value.isSupported((TemporalField) null));
        if (value instanceof Temporal) {
            for (ChronoUnit unit : ChronoUnit.values()) {
                if (((Temporal) value).isSupported(unit)) System.out.print(unit + " ");
            }
            System.out.println();
        }
    }

    public static void main(String[] args) {
        DateTimeFormatter optional = DateTimeFormatter.ofPattern("[uuuu][-MM][-dd][ HH:mm]");
        System.out.println(Year.of(-10).format(optional));
        System.out.println(YearMonth.of(2024, 2).format(optional));
        System.out.println(MonthDay.of(2, 29).format(optional));
        DateTimeFormatter numeric = new DateTimeFormatterBuilder()
            .appendValue(ChronoField.PROLEPTIC_MONTH).toFormatter();
        System.out.println(YearMonth.of(2024, 2).format(numeric));
        for (TemporalAccessor value : new TemporalAccessor[]{Year.of(2000),
                YearMonth.of(2000, 2), MonthDay.of(2, 29)}) {
            try { System.out.println(DateTimeFormatter.ISO_LOCAL_DATE.format(value)); }
            catch (DateTimeException e) { System.out.println(e); }
        }
        fields(Year.of(-999999999));
        fields(Year.of(2024));
        fields(YearMonth.of(0, 2));
        fields(YearMonth.of(999999999, 12));
        fields(MonthDay.of(2, 29));
        fields(MonthDay.of(4, 15));
        fields(MonthDay.of(12, 31));
    }
}

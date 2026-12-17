import java.time.*;
import java.time.chrono.JapaneseDate;
import java.time.temporal.*;

public class CalendarEnumProbe {
    static final long[] shifts = {Long.MIN_VALUE, -13, -7, -1, 0, 1, 7, 12, 13, Long.MAX_VALUE};

    static void fields(TemporalAccessor value, ChronoField field) {
        System.out.println(value.isSupported(field));
        System.out.println(value.isSupported(null));
        System.out.println(value.get(field) + "/" + value.getLong(field) + "/" + value.range(field));
        System.out.println(value.query(TemporalQueries.precision()));
        System.out.println(value.query(TemporalQueries.chronology()));
        System.out.println(value.query(TemporalQueries.localDate()));
        System.out.println(value.query(t -> Integer.toString(t.get(field))) + "!");
        try {
            value.getLong(ChronoField.YEAR);
            throw new AssertionError();
        } catch (UnsupportedTemporalTypeException ex) {
            System.out.println(ex.getMessage());
        }
    }

    public static void main(String[] args) {
        LocalDate date = LocalDate.of(2024, 1, 31);
        for (Month month : Month.values()) {
            fields(month, ChronoField.MONTH_OF_YEAR);
            System.out.println(month.minLength() + "/" + month.maxLength() + "/" + month.firstMonthOfQuarter());
            for (boolean leap : new boolean[]{false, true}) {
                System.out.println(month.length(leap) + "/" + month.firstDayOfYear(leap));
            }
            System.out.println(month.adjustInto(date));
            for (long n : shifts) System.out.println(month.plus(n) + "/" + month.minus(n));
        }
        for (DayOfWeek day : DayOfWeek.values()) {
            fields(day, ChronoField.DAY_OF_WEEK);
            System.out.println(day.adjustInto(date));
            for (long n : shifts) System.out.println(day.plus(n) + "/" + day.minus(n));
        }
        System.out.println(Month.from(Month.APRIL));
        System.out.println(Month.from(YearMonth.of(2024, 5)));
        JapaneseDate japanese = JapaneseDate.from(date);
        System.out.println(Month.from(japanese));
        try {
            Month.MARCH.adjustInto(japanese);
            throw new AssertionError();
        } catch (DateTimeException ex) {
            System.out.println(ex.getMessage());
        }
        try {
            Month.from(LocalTime.NOON);
            throw new AssertionError();
        } catch (DateTimeException ex) {
            System.out.println(ex.getMessage());
        }
    }
}

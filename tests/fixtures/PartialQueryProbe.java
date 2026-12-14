import java.time.*;
import java.time.temporal.*;

public class PartialQueryProbe {
    static void query(TemporalAccessor value) {
        System.out.println(value.query(TemporalQueries.chronology()));
        System.out.println(value.query(TemporalQueries.precision()));
        System.out.println(value.query(TemporalQueries.zone()) == null);
        System.out.println(value.query(TemporalQueries.localDate()) == null);
        System.out.println(value.query(t -> t == value) == Boolean.TRUE);
    }

    public static void main(String[] args) {
        LocalDate leap = LocalDate.of(2000, 2, 29);
        Year year = Year.from(leap);
        YearMonth month = YearMonth.from(leap);
        MonthDay day = MonthDay.from(leap);
        System.out.println(year + "/" + month + "/" + day);
        System.out.println(Year.from(year) == year);
        System.out.println(YearMonth.from(month) == month);
        System.out.println(MonthDay.from(day) == day);
        System.out.println(Year.from(month));
        query(year);
        query(month);
        query(day);
        try { Year.from(day); throw new AssertionError(); }
        catch (DateTimeException e) { System.out.println(e + "/" + e.getCause()); }
        try { MonthDay.from(year); throw new AssertionError(); }
        catch (DateTimeException e) { System.out.println(e + "/" + e.getCause()); }
        try { YearMonth.from(year); throw new AssertionError(); }
        catch (DateTimeException e) { System.out.println(e + "/" + e.getCause()); }
    }
}

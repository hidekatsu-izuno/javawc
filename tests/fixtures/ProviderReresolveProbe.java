import java.time.*;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.*;
import static java.time.temporal.ChronoField.*;

public class ProviderReresolveProbe extends ProviderWeekResolveProbe {
    int calls;
    public ChronoLocalDate resolveDate(Map<TemporalField, Long> m, ResolverStyle style) {
        System.out.println("calendar " + ++calls + " " + m.size() + " " + m.get(YEAR) + " " + m.get(DAY_OF_YEAR));
        return super.resolveDate(m, style);
    }

    class Day extends FormatterCustomFieldProbe.Digit {
        Day() { super(0); }
        public TemporalAccessor resolve(Map<TemporalField,Long> m, TemporalAccessor partial, ResolverStyle style) {
            long n = m.get(this);
            System.out.println("field " + n + " " + style);
            if (n == 0) return null;
            m.remove(this);
            if (n == 1) return date(2024, 1, 1);
            if (n == 2) return LocalDate.of(2024, 2, 1);
            if (n == 3) return date(2024, 1, 1).atTime(LocalTime.NOON);
            if (n == 4) return date(2024, 1, 1).atTime(LocalTime.NOON).atZone(ZoneId.of("Asia/Tokyo"));
            m.put(DAY_OF_YEAR, n);
            return null;
        }
    }
    void check(DateTimeFormatter f, String input) {
        calls = 0;
        System.out.println(input);
        try {
            TemporalAccessor t = f.withChronology(this).parse(input);
            System.out.println(t.query(TemporalQueries.localDate()) + " " + t.query(TemporalQueries.localTime())
                + " " + t.query(TemporalQueries.zone()) + " " + (t.isSupported(YEAR) ? t.getLong(YEAR) : -1));
        } catch (DateTimeParseException e) {
            System.out.println(e.getErrorIndex() + " " + e.getCause());
        }
    }

    public static void main(String[] args) {
        ProviderReresolveProbe c = new ProviderReresolveProbe();
        Day field = c.new Day();
        DateTimeFormatter f = new DateTimeFormatterBuilder().appendValue(field).toFormatter(Locale.US);
        for (String s : new String[]{"0", "1", "2", "3", "4"}) c.check(f, s);
        f = new DateTimeFormatterBuilder().appendPattern("uuuu/").appendValue(field).toFormatter(Locale.US);
        for (String s : new String[]{"2020/29", "2024/59", "2024/88"}) c.check(f, s);
        c.check(DateTimeFormatter.ofPattern("YYYY-'W'ww-e", Locale.US), "2024-W20-1");
        c.check(DateTimeFormatter.ofPattern("uuuu-DDD", Locale.US), "2024-059");
    }
}

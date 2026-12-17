import java.time.*;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.*;
import static java.time.temporal.ChronoField.*;

public class ProviderWeekProbe extends ProviderParseProbe {
    // The calendar year starts on February 1. The thirteenth month includes
    // any days left after the first twelve 28-day months.
    final class Shifted implements ChronoLocalDate {
        final LocalDate iso;
        final int year;
        final int ordinal;
        Shifted(LocalDate d) {
            iso = d;
            year = d.getMonthValue() == 1 ? d.getYear() - 1 : d.getYear();
            ordinal = (int)(d.toEpochDay() - LocalDate.of(year, 2, 1).toEpochDay()) + 1;
        }
        public Chronology getChronology() { return ProviderWeekProbe.this; }
        public int lengthOfMonth() { return ordinal > 336 ? lengthOfYear() - 336 : 28; }
        public int lengthOfYear() { return Year.isLeap(year) ? 366 : 365; }
        public long getLong(TemporalField f) {
            if (f == YEAR) return year;
            if (f == DAY_OF_YEAR) return ordinal;
            if (f == DAY_OF_MONTH) return ordinal > 336 ? ordinal - 336 : (ordinal - 1) % 28 + 1;
            if (f == MONTH_OF_YEAR) return Math.min((ordinal - 1) / 28 + 1, 13);
            if (!(f instanceof ChronoField)) return f.getFrom(this);
            return iso.getLong(f);
        }
        public ValueRange range(TemporalField f) {
            if (f == DAY_OF_MONTH) return ValueRange.of(1, lengthOfMonth());
            if (f == DAY_OF_YEAR) return ValueRange.of(1, lengthOfYear());
            if (!(f instanceof ChronoField)) return f.rangeRefinedBy(this);
            return f.range();
        }
        public Shifted plus(long n, TemporalUnit u) { return new Shifted(iso.plus(n, u)); }
        public ChronoPeriod until(ChronoLocalDate end) { throw new AssertionError(); }
        public long until(Temporal end, TemporalUnit unit) { throw new AssertionError(); }
    }
    public ChronoLocalDate date(TemporalAccessor t) { return new Shifted(LocalDate.from(t)); }
    public ChronoLocalDate resolveDate(Map<TemporalField,Long> m, ResolverStyle style) {
        if (!m.containsKey(YEAR) || !m.containsKey(DAY_OF_YEAR)) return null;
        return new Shifted(LocalDate.of(m.remove(YEAR).intValue(), 2, 1).plusDays(m.remove(DAY_OF_YEAR)-1));
    }
    public static void main(String[] args) {
        ProviderWeekProbe c = new ProviderWeekProbe();
        DateTimeFormatter parser = DateTimeFormatter.ofPattern("uuuu-DDD", Locale.US).withChronology(c);
        for (Locale locale : new Locale[]{Locale.US, Locale.FRANCE}) {
            WeekFields w = WeekFields.of(locale);
            DateTimeFormatter fmt = DateTimeFormatter.ofPattern("YYYY-'W'ww-e c W YY", locale).withChronology(c);
            for (int year : new int[]{2019, 2020, 2024}) {
                for (int d : new int[]{1, 2, 5, 28, 29, 120, 336, 360, 364, 365}) {
                    ChronoLocalDate date = c.new Shifted(LocalDate.of(year, 2, 1).plusDays(d - 1));
                    TemporalAccessor parsed = parser.parse(parser.format(date));
                    System.out.println(locale + " " + year + "/" + d + " " + fmt.format(date) + " " + fmt.format(parsed));
                    for (TemporalField f : new TemporalField[]{w.dayOfWeek(), w.weekOfMonth(), w.weekOfYear(),
                            w.weekOfWeekBasedYear(), w.weekBasedYear()}) {
                        System.out.println(f.getFrom(date) + " " + f.rangeRefinedBy(date)
                            + " " + parsed.getLong(f) + " " + f.getFrom(parsed) + " " + f.rangeRefinedBy(parsed));
                    }
                }
            }
        }
    }
}

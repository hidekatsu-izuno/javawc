import java.time.*;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.*;
import static java.time.temporal.ChronoField.*;

public class ProviderParseProbe extends ChronologyDefaultsProbe {
    public String getCalendarType() { return "gregory"; }
    int eraValue(int fallback) { return fallback; }
    final class Date implements ChronoLocalDate {
        final LocalDate iso;
        Date(LocalDate iso) { this.iso = iso; }
        public Chronology getChronology() { return ProviderParseProbe.this; }
        public String toString() { return "Sample " + iso; }
        public Date plus(long n, TemporalUnit u) { return new Date(iso.plus(n, u)); }
        public int lengthOfMonth() { return 28; }
        public long getLong(TemporalField f) {
            if (f == ERA) return eraValue(iso.get(ERA));
            if (f == MONTH_OF_YEAR) return (iso.getDayOfYear() - 1) / 28 + 1;
            if (f == DAY_OF_MONTH) return (iso.getDayOfYear() - 1) % 28 + 1;
            return iso.getLong(f);
        }
        public ChronoPeriod until(ChronoLocalDate end) { throw new AssertionError(); }
        public long until(Temporal end, TemporalUnit unit) { throw new AssertionError(); }
    }
    public ChronoLocalDate resolveDate(Map<TemporalField,Long> m, ResolverStyle style) {
        System.out.print(style + " " + m.size());
        for (ChronoField f : ChronoField.values()) {
            if (m.containsKey(f)) System.out.print(" " + f + "=" + m.get(f));
        }
        System.out.println();
        if (m.containsKey(YEAR_OF_ERA)) m.put(YEAR, m.remove(YEAR_OF_ERA));
        if (!m.containsKey(YEAR)) return null;
        if (m.containsKey(DAY_OF_YEAR)) {
            return new Date(LocalDate.ofYearDay(m.remove(YEAR).intValue(), m.remove(DAY_OF_YEAR).intValue()));
        }
        if (!m.containsKey(DAY_OF_MONTH)) return null;
        int year = m.remove(YEAR).intValue();
        int month = m.remove(MONTH_OF_YEAR).intValue();
        int day = m.remove(DAY_OF_MONTH).intValue();
        if (month == 0) return LocalDate.of(year, 1, 1);
        if (month > 13) throw new DateTimeException("bad month " + month);
        return new Date(LocalDate.ofYearDay(year, (month - 1) * 28 + day));
    }

    void check(DateTimeFormatter formatter, String text) {
        try {
            TemporalAccessor t = formatter.withChronology(this).parse(text);
            System.out.print(Chronology.from(t) == this);
            for (ChronoField f : new ChronoField[] {YEAR, YEAR_OF_ERA, MONTH_OF_YEAR, DAY_OF_MONTH,
                    DAY_OF_YEAR, EPOCH_DAY, HOUR_OF_DAY, MINUTE_OF_HOUR, OFFSET_SECONDS, INSTANT_SECONDS}) {
                if (t.isSupported(f)) System.out.print(" " + f + "=" + t.getLong(f));
            }
            System.out.println();
            if (t.isSupported(EPOCH_DAY)) System.out.println(LocalDate.from(t));
        } catch (DateTimeParseException e) {
            System.out.println(e + " " + e.getErrorIndex() + " " + e.getCause());
        }
    }
    public static void main(String[] args) {
        ProviderParseProbe c = new ProviderParseProbe();
        for (ResolverStyle style : ResolverStyle.values()) {
            DateTimeFormatter f = DateTimeFormatter.ofPattern("uuuu-MM-dd", Locale.US).withResolverStyle(style);
            for (String text : new String[]{"2024-13-28", "2023-02-01", "2024-14-01", "2024-00-01", "2024-#1-01"})
                c.check(f, text);
            c.check(DateTimeFormatter.ofPattern("yyyy-MM").withResolverStyle(style), "2023-13");
        }
        c.check(DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm:ssXXX"), "2024-13-01 03:04:05+02:00");
        c.check(DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm"), "2024-13-01 24:00");
        c.check(DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm").withResolverStyle(ResolverStyle.LENIENT),
                "2024-13-01 51:01");
        c.check(DateTimeFormatter.ofPattern("uuuu-MM-dd EEE", Locale.US), "2024-13-01 Mon");
        c.check(DateTimeFormatter.ofPattern("uuuu-MM-dd EEE", Locale.US), "2024-13-01 Thu");
        c.check(DateTimeFormatter.ISO_LOCAL_DATE, "2023-13-02");
        c.check(DateTimeFormatter.ISO_ORDINAL_DATE, "2024-089");
        c.check(DateTimeFormatter.ISO_OFFSET_DATE_TIME, "2024-13-01T12:30Z");
        c.check(DateTimeFormatter.ofPattern("HH:mm"), "12:15");
        DateTimeFormatter f = DateTimeFormatter.ofPattern("uuuu-MM-dd").withChronology(c);
        System.out.println(f.parse("2023-13-01", TemporalQueries.localDate()));
        System.out.println(LocalDate.parse("2023-13-01", f));
    }
}

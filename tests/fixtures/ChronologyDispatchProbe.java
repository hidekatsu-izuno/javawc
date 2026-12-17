import java.time.format.ResolverStyle;
import java.util.*;
import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;

public class ChronologyDispatchProbe implements TemporalAccessor {
    final Chronology chronology = new Chronology() {
        public ChronoZonedDateTime<?> zonedDateTime(TemporalAccessor temporal) {
            if (temporal != ChronologyDispatchProbe.this) throw new AssertionError();
            return Instant.EPOCH.atZone(ZoneOffset.ofHours(2));
        }
        public String getId() { return "probe"; }
        public String toString() { return getId(); }
        public String getCalendarType() { return null; }
        public int compareTo(Chronology other) { return getId().compareTo(other.getId()); }
        public boolean isLeapYear(long year) { return IsoChronology.INSTANCE.isLeapYear(year); }
        public ChronoLocalDate date(int y, int m, int d) { return LocalDate.of(y, m, d); }
        public ChronoLocalDate dateYearDay(int y, int d) { return LocalDate.ofYearDay(y, d); }
        public ChronoLocalDate dateEpochDay(long d) { return LocalDate.ofEpochDay(d); }
        public ChronoLocalDate date(TemporalAccessor value) { return LocalDate.from(value); }
        public ValueRange range(ChronoField field) { return field.range(); }
        public int prolepticYear(Era era, int year) {
            System.out.println("year " + era + " " + year);
            return era == IsoEra.CE ? 2000 + year : 2001 - year;
        }
        public Era eraOf(int n) { throw new UnsupportedOperationException(); }
        public List<Era> eras() { return Collections.emptyList(); }
        public ChronoLocalDate resolveDate(Map<TemporalField, Long> fields, ResolverStyle style) {
            throw new UnsupportedOperationException();
        }
    };
    public boolean isSupported(TemporalField field) { return false; }
    public long getLong(TemporalField field) { throw new AssertionError(); }
    @SuppressWarnings("unchecked")
    public <R> R query(TemporalQuery<R> query) {
        return query == TemporalQueries.chronology() ? (R) chronology : TemporalAccessor.super.query(query);
    }
    public static void main(String[] args) throws ReflectiveOperationException {
        ChronologyDispatchProbe value = new ChronologyDispatchProbe();
        System.out.println(Chronology.from(value) == value.chronology);
        System.out.println(ChronoZonedDateTime.from(value));
        Chronology cal = value.chronology;
        System.out.println(cal.date(IsoEra.CE, 24, 2, 29));
        System.out.println(cal.dateYearDay(IsoEra.BCE, 1, 60));
        System.out.println(cal.localDateTime(LocalDateTime.of(2000, 2, 29, 12, 34)));
        ChronoPeriod period = cal.period(2, -3, 4);
        System.out.println(period.getChronology() == cal);
        System.out.println(period);
        try { System.out.println(Chronology.class.getMethod("isIsoBased").invoke(cal)); }
        catch (NoSuchMethodException e) { System.out.println("absent"); }
    }
}

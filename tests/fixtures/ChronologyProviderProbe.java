import java.time.chrono.*;
import java.time.format.ResolverStyle;
import java.time.temporal.*;
import java.util.*;

public class ChronologyProviderProbe {
    public static final class Provider extends AbstractChronology {
        public Provider() { System.out.println("created"); }
        public String getId() { return "Custom"; }
        public String getCalendarType() { return "custom"; }
        public boolean isLeapYear(long year) { throw new AssertionError(); }
        public ChronoLocalDate date(int y, int m, int d) { throw new AssertionError(); }
        public ChronoLocalDate dateYearDay(int y, int d) { throw new AssertionError(); }
        public ChronoLocalDate dateEpochDay(long d) { throw new AssertionError(); }
        public ChronoLocalDate date(TemporalAccessor value) { throw new AssertionError(); }
        public ValueRange range(ChronoField f) { throw new AssertionError(); }
        public int prolepticYear(Era era, int year) { throw new AssertionError(); }
        public Era eraOf(int n) { throw new AssertionError(); }
        public List<Era> eras() { throw new AssertionError(); }
        public ChronoLocalDate resolveDate(Map<TemporalField,Long> fields, ResolverStyle style) {
            throw new AssertionError();
        }
    }
    public static void main(String[] args) {
        System.out.println(Chronology.of("roc"));
        Set<Chronology> all = Chronology.getAvailableChronologies();
        System.out.println(all.size());
        for (Chronology c : all) {
            if (c instanceof Provider) System.out.println(c.getId());
        }
        Chronology a = Chronology.of("Custom");
        Chronology b = Chronology.of("custom");
        System.out.println(a + " " + a.equals(b) + " " + a.compareTo(b));
        System.out.println(a.equals(a) + " " + a.equals(null) + " " + a.equals("Custom"));
        System.out.println(a.equals(IsoChronology.INSTANCE) + " " + all.contains(a));
        System.out.println(a.hashCode() == (a.getClass().hashCode() ^ a.getId().hashCode()));
        System.out.println(a.getId() + " " + b.getCalendarType() + " " + (a == b));
        System.out.println(Chronology.ofLocale(Locale.forLanguageTag("en-u-ca-custom")).getId());
    }
}

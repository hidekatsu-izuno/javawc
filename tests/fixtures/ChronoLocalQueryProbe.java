import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;

public class ChronoLocalQueryProbe {
    static final class Date implements ChronoLocalDate {
        public Chronology getChronology() { return IsoChronology.INSTANCE; }
        public int lengthOfMonth() { return 31; }
        public boolean isSupported(TemporalField f) { return false; }
        public long getLong(TemporalField f) { throw new AssertionError(); }
        public ChronoPeriod until(ChronoLocalDate d) { throw new AssertionError(); }
        public long until(Temporal t, TemporalUnit u) { throw new AssertionError(); }
    }

    static final class Stamp implements ChronoLocalDateTime<Date> {
        public Date toLocalDate() { return new Date(); }
        public LocalTime toLocalTime() { return LocalTime.NOON; }
        public boolean isSupported(TemporalField f) { return false; }
        public long getLong(TemporalField f) { throw new AssertionError(); }
        public Stamp with(TemporalField f, long n) { throw new AssertionError(); }
        public Stamp plus(long n, TemporalUnit u) { throw new AssertionError(); }
        public long until(Temporal t, TemporalUnit u) { throw new AssertionError(); }
        public ChronoZonedDateTime<Date> atZone(ZoneId z) { throw new AssertionError(); }
    }

    public static void main(String[] args) {
        for (TemporalAccessor value : new TemporalAccessor[] {new Date(), new Stamp()}) {
            System.out.println(value.query(TemporalQueries.chronology()) == IsoChronology.INSTANCE);
            System.out.println(value.query(TemporalQueries.precision()));
            System.out.println(value.query(TemporalQueries.localTime()));
            System.out.println(value.query(TemporalQueries.zone()));
            System.out.println(value.query(TemporalQueries.zoneId()));
            System.out.println(value.query(TemporalQueries.offset()));
            System.out.println(value.query(t -> t.getClass().getSimpleName()) + "!");
        }
    }
}

import java.time.*;
import java.time.chrono.*;
import java.time.format.TextStyle;
import java.time.temporal.*;
import java.util.*;

public class ChronologyDefaultsProbe extends AbstractChronology {
    private String type;
    public String getId() { return "Sample"; }
    public String getCalendarType() { return type; }
    public boolean isLeapYear(long year) { return Year.isLeap(year); }
    public ChronoLocalDate date(int y, int m, int d) { return LocalDate.of(y, m, d); }
    public ChronoLocalDate dateYearDay(int y, int d) { return LocalDate.ofYearDay(y, d); }
    public ChronoLocalDate dateEpochDay(long d) { return LocalDate.ofEpochDay(d); }
    public ChronoLocalDate date(TemporalAccessor t) {
        System.out.println("date " + (t instanceof LocalDate));
        return LocalDate.from(t).plusDays(1);
    }
    public ValueRange range(ChronoField f) { return f.range(); }
    public int prolepticYear(Era era, int year) { return IsoChronology.INSTANCE.prolepticYear(era, year); }
    public Era eraOf(int n) { return IsoEra.of(n); }
    public List<Era> eras() { return IsoChronology.INSTANCE.eras(); }

    static class OverrideClock extends ChronologyDefaultsProbe {
        public ChronoLocalDate dateNow(Clock c) {
            ZoneId zone = c.getZone();
            if (zone.equals(ZoneOffset.MAX)) throw new DateTimeException("MAX");
            return LocalDate.of(2000, 1, zone.equals(ZoneOffset.MIN) ? 2 : 1);
        }
    }

    public static void main(String[] args) {
        ChronologyDefaultsProbe provider = new ChronologyDefaultsProbe();
        Chronology cal = provider;
        for (ZoneId zone : new ZoneId[] {ZoneOffset.MIN, ZoneOffset.UTC, ZoneOffset.MAX}) {
            System.out.println(cal.dateNow(Clock.fixed(Instant.EPOCH, zone)));
        }
        try { cal.dateNow((Clock)null); } catch (NullPointerException e) { System.out.println(e); }
        Chronology override = new OverrideClock();
        System.out.println(override.dateNow());
        System.out.println(override.dateNow(ZoneOffset.MIN));
        try { override.dateNow(ZoneOffset.MAX); } catch (DateTimeException e) { System.out.println(e); }
        try { override.dateNow((ZoneId)null); } catch (NullPointerException e) { System.out.println(e); }
        for (String type : new String[] {null, "custom", "iso8601", "roc", "buddhist", "japanese", "islamic-umalqura"}) {
            provider.type = type;
            System.out.print(type + " ");
            for (Locale locale : new Locale[] {Locale.US, Locale.JAPAN, Locale.FRANCE}) {
                System.out.print(cal.getDisplayName(TextStyle.FULL, locale) + "/");
            }
            System.out.println();
        }
        try { cal.getDisplayName(null, Locale.US); } catch (NullPointerException e) { System.out.println(e); }
        try { cal.getDisplayName(TextStyle.SHORT, null); } catch (NullPointerException e) { System.out.println(e); }
    }
}

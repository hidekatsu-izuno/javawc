import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;

public class IsoChronologyProbe {
    public static void main(String[] args) throws Exception {
        IsoChronology iso = IsoChronology.INSTANCE;
        Chronology api = Chronology.from(Instant.EPOCH);
        System.out.println(api == iso);
        System.out.println(Chronology.from(LocalDate.MIN) == iso);
        System.out.println(Chronology.from(LocalTime.NOON) == iso);
        System.out.println(iso.date(2000, 2, 29));
        System.out.println(api.date(0, 2, 29));
        System.out.println(iso.dateYearDay(2024, 366));
        System.out.println(api.dateYearDay(1900, 60));
        for (long day : new long[] {LocalDate.MIN.toEpochDay(), -1, 0, 1, LocalDate.MAX.toEpochDay()}) {
            System.out.println(iso.dateEpochDay(day));
            System.out.println(api.dateEpochDay(day));
        }
        for (ZoneId zone : new ZoneId[] {ZoneOffset.MIN, ZoneOffset.MAX, ZoneId.of("Europe/Paris")}) {
            Instant instant = Instant.ofEpochSecond(-1, 999999999);
            Clock clock = Clock.fixed(instant, zone);
            System.out.println(LocalDate.now(clock));
            System.out.println(api.dateNow(clock));
            System.out.println(iso.dateNow(clock));
            ZonedDateTime value = iso.zonedDateTime(instant, zone);
            System.out.println(value);
            System.out.println(api.zonedDateTime(instant, zone));
            System.out.println(api.zonedDateTime(value) == value);
            System.out.println(iso.zonedDateTime(value) == value);
            System.out.println(api.date(value));
            System.out.println(iso.date(value));
            System.out.println(api.localDateTime(value));
            System.out.println(iso.localDateTime(value));
        }
        System.out.println(iso.dateNow() != null);
        System.out.println(api.dateNow() != null);
        System.out.println(iso.dateNow(ZoneOffset.UTC) != null);
        System.out.println(api.dateNow(ZoneOffset.UTC) != null);
        System.out.println(iso.period(3,-2,6));
        System.out.println(api.period(-1,3,0));
        for (ChronoField f : ChronoField.values()) {
            System.out.println(api.range(f).equals(iso.range(f)));
            System.out.println(api.range(f));
        }
        try { api.date(2023,2,29); } catch (DateTimeException e) { System.out.println(e); }
        try { api.dateYearDay(2023,366); } catch (DateTimeException e) { System.out.println(e); }
        try { api.dateNow((Clock)null); } catch (NullPointerException e) { System.out.println(e); }
        try { Chronology.from(null); } catch (NullPointerException e) { System.out.println(e); }
        try { System.out.println(Chronology.class.getMethod("isIsoBased").invoke(api)); }
        catch (NoSuchMethodException e) { System.out.println("absent"); }
    }
}

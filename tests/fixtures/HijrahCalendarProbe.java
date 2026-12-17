import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;
import static java.time.temporal.ChronoField.*;

public class HijrahCalendarProbe {
    public static void main(String[] args) {
        HijrahChronology h = HijrahChronology.INSTANCE;
        Chronology c = Chronology.of("Hijrah");
        System.out.println(c + " " + c.getCalendarType() + " " + (c == h) + " " + c.eras());
        for (String n : new String[]{"islamic", "islamic-umalqura", "Hijrah-umalqura"}) {
            try { System.out.println(Chronology.of(n)); } catch (DateTimeException e) { System.out.println(e); }
        }
        for (int y : new int[]{1299,1300,1444,1445,1446,1600,1601}) {
            System.out.println(y + " " + h.isLeapYear(y));
            try {
                HijrahDate d = h.dateYearDay(y,1);
                System.out.println(d + " " + LocalDate.from(d) + " " + d.lengthOfYear() + " " + d.hashCode() + " " + d.getEra());
                System.out.println(c.date(HijrahEra.AH,y,12,29) + " " + c.dateYearDay(HijrahEra.AH,y,354));
                System.out.println(h.dateYearDay(y,355));
            } catch (RuntimeException e) { System.out.println(e); }
        }
        HijrahDate d = HijrahDate.of(1445,9,1);
        System.out.println(d + " " + d.lengthOfMonth() + " " + d.isLeapYear() + " " + d.getChronology());
        System.out.println(HijrahDate.from(LocalDate.of(2024,3,11)) + " " + h.dateEpochDay(0));
        System.out.println(h.dateNow(Clock.fixed(Instant.EPOCH,ZoneOffset.UTC)));
        System.out.println(d.withVariant(h)==d);
        for (ChronoField f : ChronoField.values()) {
            if (d.isSupported(f)) {
                System.out.println(f + " " + d.getLong(f) + " " + d.range(f) + " " + c.range(f));
                try { System.out.println(d.with(f, d.getLong(f))); } catch (RuntimeException e) { System.out.println(e); }
            }
        }
        HijrahDate end = HijrahDate.of(1447,2,28);
        for (ChronoUnit u : ChronoUnit.values()) {
            if (d.isSupported(u)) {
                System.out.println(u + " " + d.until(end,u)+" "+end.until(d,u));
                try { System.out.println(d.plus(1,u)+" "+d.minus(1,u)); } catch (RuntimeException e) { System.out.println(e); }
            }
        }
        System.out.println(d.until(end) + " " + end.until(d) + " " + d.until(LocalDate.of(2025,1,1)));
        System.out.println(d.plus(h.period(1,1,5))+" "+d.with(TemporalAdjusters.lastDayOfMonth()));
        for (int[] a : new int[][]{{1445,13,1},{1445,1,31},{1445,0,0},{1445,1,0},{1299,12,1},{1601,1,1}}) {
            try { System.out.println(h.date(a[0],a[1],a[2])); } catch (RuntimeException e) { System.out.println(e); }
        }
        for (long n : new long[]{-31827,-31826,74838,74839,100000}) {
            try { System.out.println(h.dateEpochDay(n)); } catch (RuntimeException e) { System.out.println(e); }
        }
        try { System.out.println(h.eraOf(0)); } catch (RuntimeException e) { System.out.println(e); }
    }
}

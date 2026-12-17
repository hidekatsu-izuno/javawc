import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;
import static java.time.temporal.ChronoField.*;
public class JapaneseCalendarProbe {
    public static void main(String[] args) {
        JapaneseChronology j = JapaneseChronology.INSTANCE;
        Chronology c = Chronology.of("japanese");
        System.out.println(c + " " + (j==c) + " " + c.eras());
        for (ChronoField f : new ChronoField[]{YEAR, YEAR_OF_ERA, ERA, DAY_OF_YEAR, PROLEPTIC_MONTH, ALIGNED_WEEK_OF_YEAR}) {
            try { System.out.println(f + " " + c.range(f)); }
            catch (DateTimeException ex) { System.out.println(ex); }
        }
        for (int y : new int[]{1873,1912,1926,1989,2019,2024}) {
            int first = y==1912 ? 212 : y==1926 ? 359 : y==1989 ? 8 : y==2019 ? 121 : 2;
            for (int n : new int[]{1, first-1, first, 365}) {
                JapaneseDate d = j.dateYearDay(y,n);
                System.out.println(LocalDate.from(d)+" "+d+" "+d.getEra()+" "+d.get(DAY_OF_YEAR)+"/"+d.lengthOfYear()+" "+d.range(YEAR_OF_ERA)+" "+d.isLeapYear());
                System.out.println(d.equals(JapaneseDate.from(LocalDate.from(d)))+" "+d.isSupported(ALIGNED_WEEK_OF_YEAR)+" "+d.getLong(ERA)+" "+d.range(ERA));
            }
        }
        for (JapaneseEra e : JapaneseEra.values()) {
            for (int n : new int[]{1, 2, 15, 31, 64, 0}) {
                try { System.out.println(e+" "+n+" "+j.prolepticYear(e,n)+" "+c.dateYearDay(e,n,1)); }
                catch (DateTimeException ex) { System.out.println(ex); }
            }
        }
        JapaneseDate d = JapaneseDate.of(JapaneseEra.HEISEI,31,4,30);
        JapaneseDate r = JapaneseDate.of(2019,5,1);
        System.out.println(d.plus(1,ChronoUnit.DAYS)+" "+d.until(r)+" "+d.until(r,ChronoUnit.ERAS));
        System.out.println(r.with(DAY_OF_YEAR,2)+" "+r.with(ERA,2)+" "+r.with(YEAR_OF_ERA,2));
        System.out.println(c.dateEpochDay(0)+" "+j.dateNow(Clock.fixed(Instant.EPOCH,ZoneOffset.UTC)));
        System.out.println(j.dateEpochDay(r.toEpochDay()).atTime(LocalTime.NOON));
        System.out.println(j.zonedDateTime(Instant.EPOCH, ZoneId.of("Asia/Tokyo")).toInstant());
        System.out.println(d.plus(j.period(0, 1, 1)) + " " + r.with(TemporalAdjusters.lastDayOfMonth()));
        System.out.println(j.date(2024,8,17).range(YEAR_OF_ERA)+" "+j.date(2024,8,18).range(YEAR_OF_ERA));
        try { System.out.println(j.date(null,1,1,1)); } catch (RuntimeException ex) { System.out.println(ex); }
        try { System.out.println(j.dateYearDay(null,1,1)); } catch (RuntimeException ex) { System.out.println(ex); }
        try { System.out.println(c.date(JapaneseEra.HEISEI,31,5,1)); } catch (DateTimeException ex) { System.out.println(ex); }
        try { System.out.println(JapaneseDate.of(1872,12,31)); } catch (DateTimeException ex) { System.out.println(ex); }
        try { System.out.println(j.date(1873,1,1).minus(1,ChronoUnit.DAYS)); } catch (DateTimeException ex) { System.out.println(ex); }
        try { System.out.println(d.getLong(ALIGNED_WEEK_OF_YEAR)); } catch (DateTimeException ex) { System.out.println(ex); }
        try { System.out.println(c.dateYearDay(JapaneseEra.SHOWA,1,8)); } catch (DateTimeException ex) { System.out.println(ex); }
    }
}

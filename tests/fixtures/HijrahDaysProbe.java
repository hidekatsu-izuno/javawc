import java.time.chrono.*;
import java.time.temporal.*;
public class HijrahDaysProbe {
    public static void main(String[] args) {
        HijrahChronology c = HijrahChronology.INSTANCE;
        for (int year = 1300; year <= 1600; year++) {
            long hash = 0;
            int n = 0;
            for (int month = 1; month <= 12; month++) {
                int length = c.date(year,month,1).lengthOfMonth();
                for (int day = 1; day <= length; day++) {
                    HijrahDate d = c.date(year,month,day);
                    if (!d.equals(c.dateYearDay(year,++n))) throw new AssertionError(d);
                    HijrahDate other = c.dateEpochDay(d.toEpochDay());
                    hash = hash * 31 + other.toEpochDay();
                    hash = hash * 31 + other.get(ChronoField.YEAR);
                    hash = hash * 31 + other.get(ChronoField.MONTH_OF_YEAR);
                    hash = hash * 31 + other.get(ChronoField.DAY_OF_MONTH);
                    hash = hash * 31 + other.get(ChronoField.DAY_OF_YEAR);
                    hash = hash * 31 + other.lengthOfMonth();
                }
            }
            System.out.println(year + " " + n + " " + hash + " " + c.isLeapYear(year));
        }
    }
}

import java.time.LocalDate;
import java.time.chrono.JapaneseChronology;
import java.time.chrono.JapaneseDate;
import java.time.temporal.ChronoField;

public class JapaneseDaysProbe {
    public static void main(String[] args) {
        JapaneseChronology j = JapaneseChronology.INSTANCE;
        for (int y = 1873; y <= 2100; y++) {
            long hash = 0;
            LocalDate jan = LocalDate.of(y, 1, 1);
            for (int n = 1; n <= jan.lengthOfYear(); n++) {
                JapaneseDate d = j.dateEpochDay(jan.toEpochDay() + n - 1);
                int year = d.get(ChronoField.YEAR_OF_ERA);
                int day = d.get(ChronoField.DAY_OF_YEAR);
                JapaneseDate rebuilt = j.dateYearDay(d.getEra(), year, day);
                if (!d.equals(rebuilt)) throw new AssertionError(d);
                hash = hash * 31 + d.getEra().getValue();
                hash = hash * 31 + year;
                hash = hash * 31 + day;
                hash = hash * 31 + d.lengthOfYear();
                hash = hash * 31 + d.range(ChronoField.YEAR_OF_ERA).getMaximum();
            }
            System.out.println(y + " " + hash);
        }
    }
}

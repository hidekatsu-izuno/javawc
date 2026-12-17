import java.time.*;
import java.time.chrono.*;

public class ChronologyEpochProbe {
    static void check(Chronology chronology, int year, int month, int day,
                      int hour, int minute, int second, ZoneOffset offset) {
        try {
            System.out.println(chronology.epochSecond(year, month, day, hour, minute, second, offset));
        } catch (DateTimeException | NullPointerException ex) {
            System.out.println(ex);
        }
    }

    public static void main(String[] args) {
        for (Chronology chronology : new Chronology[] {
                IsoChronology.INSTANCE, new ChronologyDispatchProbe().chronology }) {
            for (ZoneOffset offset : new ZoneOffset[] {ZoneOffset.MIN, ZoneOffset.UTC,
                    ZoneOffset.ofHoursMinutesSeconds(5, 30, 10), ZoneOffset.MAX}) {
                check(chronology, -999999999, 1, 1, 0, 0, 0, offset);
                check(chronology, 999999999, 12, 31, 23, 59, 59, offset);
                check(chronology, 0, 2, 29, 0, 0, 0, offset);
                check(chronology, 1969, 12, 31, 23, 59, 59, offset);
                check(chronology, 1970, 1, 1, 0, 0, 0, offset);
            }
            check(chronology, 2023, 2, 29, 0, 0, 0, ZoneOffset.UTC);
            check(chronology, 2024, 4, 31, 0, 0, 0, ZoneOffset.UTC);
            check(chronology, 2024, 13, 1, 24, 0, 0, ZoneOffset.UTC);
            check(chronology, 2024, 1, 1, 0, 60, 0, ZoneOffset.UTC);
            check(chronology, 2024, 1, 1, 0, 0, 60, ZoneOffset.UTC);
            check(chronology, 2024, 1, 1, 0, 0, 0, null);
            check(chronology, 2024, 1, 0, 0, 0, 0, null);
            for (Era era : new Era[] {IsoEra.CE, IsoEra.BCE, null}) {
                for (ZoneOffset offset : new ZoneOffset[] {ZoneOffset.MIN, null}) {
                    try {
                        System.out.println(chronology.epochSecond(era, 24, 3, 1, 1, 2, 3, offset));
                    } catch (NullPointerException ex) {
                        System.out.println(ex);
                    }
                }
            }
        }
    }
}

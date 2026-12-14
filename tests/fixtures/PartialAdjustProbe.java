import java.time.*;

public class PartialAdjustProbe {
    public static void main(String[] args) {
        LocalDate leap = LocalDate.of(2024, 2, 29);
        System.out.println(Year.of(1900).adjustInto(leap));
        System.out.println(YearMonth.of(2000, 2).adjustInto(LocalDate.of(2023, 1, 31)));
        System.out.println(YearMonth.of(-1, 4).adjustInto(LocalDate.of(0, 12, 31)));
        System.out.println(MonthDay.of(2, 29).adjustInto(LocalDate.of(2100, 1, 31)));
        System.out.println(leap.atTime(12, 34).with(MonthDay.of(1, 31)));
        System.out.println(leap.with(Year.of(2004)));
        for (int offset : new int[]{-2, 0, 9}) {
            Clock c = Clock.fixed(Instant.parse("2000-01-01T00:30:00Z"), ZoneOffset.ofHours(offset));
            System.out.println(Year.now(c) + "/" + YearMonth.now(c) + "/" + MonthDay.now(c));
        }
    }
}

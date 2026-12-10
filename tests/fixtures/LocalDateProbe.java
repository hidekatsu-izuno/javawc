import java.time.DayOfWeek;
import java.time.LocalDate;
import java.time.Month;
import java.time.chrono.ChronoLocalDate;
import java.time.format.DateTimeParseException;

public class LocalDateProbe {
    private static void show(LocalDate d) {
        System.out.println(d + " " + d.toEpochDay() + " " + d.getYear() + " " + d.getMonthValue() + " "
            + d.getDayOfMonth() + " " + d.getDayOfYear() + " " + d.getMonth() + " " + d.getMonth().getValue() + " "
            + d.getDayOfWeek() + " " + d.getDayOfWeek().getValue() + " " + d.lengthOfMonth() + " " + d.lengthOfYear()
            + " " + d.isLeapYear() + " " + d.hashCode());
    }
    static void fail(Runnable action) {
        try { action.run(); System.out.println("unexpected success"); }
        catch (RuntimeException e) {
            System.out.println(e.getClass().getSimpleName() + " " + e.getMessage());
            if (e instanceof DateTimeParseException) {
                DateTimeParseException parse = (DateTimeParseException)e;
                System.out.println(parse.getParsedString() + " / " + parse.getErrorIndex() + " / " + parse.getCause());
            }
        }
    }
    public static void main(String[] args) {
        LocalDate leap = LocalDate.of(2000, Month.FEBRUARY, 29);
        show(leap);
        show(LocalDate.ofYearDay(1900, 60));
        show(LocalDate.parse(new StringBuilder("-0001-02-03")));
        show(LocalDate.parse("+10000-06-30"));
        show(LocalDate.ofEpochDay(0));
        show(LocalDate.ofEpochDay(-731));
        show(LocalDate.MIN);
        show(LocalDate.MAX);
        show(leap.plusYears(1).plusMonths(1).plusWeeks(2).plusDays(4));
        show(leap.minusYears(1).minusMonths(1).minusWeeks(2).minusDays(4));
        show(leap.withYear(1900));
        show(LocalDate.of(2024, 1, 31).withMonth(2));
        show(leap.withDayOfMonth(2));
        show(leap.withDayOfYear(366));
        LocalDate other = LocalDate.of(1900, 2, 28);
        ChronoLocalDate date = leap;
        Comparable<ChronoLocalDate> cmp = date;
        System.out.println(leap.isAfter(other) + " " + date.isBefore(other) + " " + date.isEqual(leap)
            + " " + date.compareTo(other) + " " + cmp.compareTo(other) + " " + other.compareTo(date)
            + " " + leap.compareTo(leap.minusDays(2)));
        System.out.println(leap.equals(LocalDate.ofEpochDay(leap.toEpochDay())) + " " + leap.equals(null) + " " + leap.equals("date"));
        System.out.println((leap == LocalDate.from(leap)) + " " + (leap == leap.plusDays(0)) + " " + (leap == leap.withYear(2000)));
        System.out.println(Month.of(2) + " " + DayOfWeek.of(4) + " " + Month.values().length + " " + DayOfWeek.valueOf("MONDAY"));
        LocalDate today = LocalDate.now();
        System.out.println(today.plusDays(1).isAfter(today));
        fail(() -> LocalDate.of(1000000000, 1, 1));
        fail(() -> LocalDate.of(2001, 2, 29));
        fail(() -> LocalDate.ofYearDay(2001, 366));
        fail(() -> LocalDate.of(2001, 1, 1).plusYears(Long.MAX_VALUE));
        fail(() -> LocalDate.MAX.plusDays(1));
        fail(() -> LocalDate.MIN.minusDays(1));
        fail(() -> LocalDate.MAX.plusDays(Long.MAX_VALUE));
        fail(() -> LocalDate.MAX.plusWeeks(Long.MAX_VALUE));
        fail(() -> LocalDate.ofEpochDay(Long.MAX_VALUE));
        fail(() -> LocalDate.parse("2001-02-29"));
        fail(() -> LocalDate.parse("2001-2-01"));
        fail(() -> LocalDate.parse("2001-02-01xyz"));
        fail(() -> LocalDate.parse("+2001-02-01"));
        fail(() -> LocalDate.parse(null));
    }
}

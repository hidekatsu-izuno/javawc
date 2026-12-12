import java.time.*;
import java.time.format.DateTimeParseException;

public class YearMonthProbe {
    public static void main(String[] args) {
        YearMonth leap = YearMonth.of(2024, Month.FEBRUARY);
        for (String input : new String[]{"2024-02", "1900-02", "0000-01", "-0001-12", "+10000-01",
                "-999999999-01", "+999999999-12"}) {
            YearMonth ym = YearMonth.parse(input);
            System.out.println(ym + "/" + ym.getYear() + "/" + ym.getMonth() + "/" + ym.getMonthValue()
                    + "/" + ym.isLeapYear() + "/" + ym.lengthOfMonth() + "/" + ym.lengthOfYear());
            System.out.println(ym.atDay(1) + "/" + ym.atEndOfMonth() + "/" + ym.hashCode());
            System.out.println(ym.equals(leap) + "/" + ym.compareTo(leap) + "/"
                    + ym.isBefore(leap) + "/" + ym.isAfter(leap));
        }
        System.out.println(leap.isValidDay(0) + "/" + leap.isValidDay(29) + "/" + leap.isValidDay(30));
        System.out.println(leap.plusYears(1).atEndOfMonth() + "/" + leap.minusYears(4));
        System.out.println(leap.minusMonths(26) + "/" + leap.plusMonths(13));
        System.out.println(leap.withYear(2000).withMonth(11));
        System.out.println(leap.equals(YearMonth.of(2024, 2)));
        System.out.println(leap == leap.plusMonths(0));
        for (String bad : new String[]{"2024-13", "2024-0", "2024-01-01", "-0000-02"}) {
            try { YearMonth.parse(bad); throw new AssertionError(); }
            catch (DateTimeParseException e) { System.out.println(e.getParsedString() + "/" + e.getErrorIndex()); }
        }
        try { leap.atDay(30); throw new AssertionError(); }
        catch (DateTimeException e) { System.out.println(e.getMessage()); }
    }
}

import java.time.*;
import java.time.format.DateTimeParseException;

public class PartialDateProbe {
    public static void main(String[] args) {
        Year y = Year.of(2000);
        for (String text : new String[]{"1", "0000", "-0012", "+10000", "1900", "2000", "2024"}) {
            Year n = Year.parse(text);
            System.out.println(n + "/" + n.getValue() + "/" + n.hashCode() + "/"
                    + n.isLeap() + "/" + n.length() + "/" + n.atDay(60) + "/" + n.atMonth(12));
            System.out.println(n.compareTo(y) + "/" + n.isAfter(y) + "/" + n.isBefore(y)
                    + "/" + n.equals(y) + "/" + n.plusYears(2).minusYears(1));
        }
        System.out.println(Year.isLeap(2400) + "/" + Year.isLeap(2100));
        MonthDay leap = MonthDay.of(Month.FEBRUARY, 29);
        for (String text : new String[]{"--01-31", "--02-29", "--04-30", "--12-31"}) {
            MonthDay date = MonthDay.parse(text);
            System.out.println(date + "/" + date.getMonth() + "/" + date.getMonthValue()
                    + "/" + date.getDayOfMonth() + "/" + date.hashCode());
            System.out.println(date.compareTo(leap) + "/" + date.equals(leap) + "/"
                    + date.isBefore(leap) + "/" + date.isAfter(leap));
            System.out.println(date.isValidYear(1900) + "/" + date.atYear(1900) + "/"
                    + date.atYear(2000) + "/" + date.withMonth(2).withDayOfMonth(1));
        }
        for (String invalid : new String[]{"--02-30", "--04-31", "--13-01", "--1-01"}) {
            try { MonthDay.parse(invalid); throw new AssertionError(); }
            catch (DateTimeParseException e) { System.out.println(e.getParsedString() + "/" + e.getErrorIndex()); }
        }
        try { Year.parse("00000000000"); throw new AssertionError(); }
        catch (DateTimeParseException e) { System.out.println(e.getErrorIndex()); }
        try { MonthDay.of(2,30); throw new AssertionError(); }
        catch (DateTimeException e) { System.out.println(e.getMessage()); }
    }
}

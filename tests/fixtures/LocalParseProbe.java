import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.LocalTime;
import java.time.MonthDay;
import java.time.Year;
import java.time.YearMonth;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeParseException;

public class LocalParseProbe {
    public static void main(String[] args) {
        DateTimeFormatter combined = DateTimeFormatter.ofPattern("dd/MM/uuuu HH.mm.ss");
        StringBuilder input = new StringBuilder("29/02/2024 12.34.56");
        System.out.println(LocalDate.parse(input, combined));
        System.out.println(LocalTime.parse(input, combined));
        System.out.println(LocalDateTime.parse(input, combined));
        System.out.println(Year.parse(input, combined));
        System.out.println(YearMonth.parse("12/2025", DateTimeFormatter.ofPattern("MM/uuuu")));
        System.out.println(MonthDay.parse("29/02", DateTimeFormatter.ofPattern("dd/MM")));
        System.out.println(LocalDate.parse("2024-02-29", DateTimeFormatter.ISO_LOCAL_DATE));
        try { LocalTime.parse("2024-02-29", DateTimeFormatter.ISO_LOCAL_DATE); throw new AssertionError(); }
        catch (DateTimeParseException e) {
            System.out.println(e.getParsedString());
            System.out.println(e.getErrorIndex());
            System.out.println(e.getCause().getClass().getSimpleName());
        }
        try { LocalDate.parse("2023-02-29", DateTimeFormatter.ISO_LOCAL_DATE); throw new AssertionError(); }
        catch (DateTimeParseException e) { System.out.println(e.getErrorIndex()); }
        try { LocalDateTime.parse(input, null); throw new AssertionError(); }
        catch (NullPointerException e) { System.out.println(e.getClass().getSimpleName()); }
    }
}

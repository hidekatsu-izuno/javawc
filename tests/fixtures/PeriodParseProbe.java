import java.time.Period;
import java.time.format.DateTimeParseException;

public class PeriodParseProbe {
    public static void main(String[] args) {
        for (String input : new String[]{"P0D", "P1Y2M3W4D", "-p2y-3m+4w-5d", "+P-1W7D", "P00006M",
                "P2147483647Y-2147483648D", "P", "P1M2Y", "P2W1W", "P1", "PT2H", "P 1D",
                "P2147483648Y", "-P-2147483648Y", "P306783379W", "P306783378W2D", "P１Y"}) {
            try {
                Period result = Period.parse(new StringBuilder(input));
                System.out.println(result.toString());
                System.out.println(result == Period.ZERO);
            } catch (ArithmeticException e) {
                System.out.println(e.getMessage());
            } catch (DateTimeParseException e) {
                System.out.println(e.getMessage());
                System.out.println(e.getParsedString());
                System.out.println(e.getErrorIndex());
                System.out.println(e.getCause() == null ? "none" : e.getCause().getClass().getSimpleName());
            }
        }
        try { Period.parse(null); throw new AssertionError(); }
        catch (NullPointerException ex) { System.out.println(ex.getClass().getSimpleName()); }
    }
}

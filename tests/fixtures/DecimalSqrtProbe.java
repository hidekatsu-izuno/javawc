import java.math.*;

public class DecimalSqrtProbe {
    public static void main(String[] args) {
        for (String input : new String[]{"0.000", "-2", "1.0000", "2", "3", "2.25", "6.25",
                "0.010", "0.00000125", "100.00", "1E+5", "9E-13", "1.234567890123456789",
                "998001", "999999", "12345678901234567890123456789.25", "1E-1000000000"}) {
            BigDecimal value = new BigDecimal(input);
            for (int p : new int[]{0, 1, 2, 7, 34}) for (RoundingMode mode : RoundingMode.values()) {
                MathContext mc = new MathContext(p, mode);
                try { System.out.println(input + " " + mc + " " + value.sqrt(mc)); }
                catch (ArithmeticException e) { System.out.println(input + " " + mc + " " + e.getMessage()); }
            }
        }
    }
}

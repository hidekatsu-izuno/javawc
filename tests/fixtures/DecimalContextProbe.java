import java.math.*;

public class DecimalContextProbe {
    static Object evaluate(int i, BigDecimal a, BigDecimal b, MathContext mc) {
        switch (i) {
            case 0: return a.add(b, mc);
            case 1: return a.subtract(b, mc);
            case 2: return a.multiply(b, mc);
            case 3: return a.divide(b, mc);
            case 4: return a.divideToIntegralValue(b, mc);
            case 5: return a.remainder(b, mc);
            case 6: {
                BigDecimal[] pair = a.divideAndRemainder(b, mc);
                return pair[0] + "/" + pair[1];
            }
            case 7: return a.abs(mc);
            case 8: return a.negate(mc);
            case 9: return a.pow(-3, mc);
            case 10: return a.pow(13, mc);
            case 11: return new BigDecimal(a.toString(), mc);
            case 12: return new BigDecimal(a.unscaledValue(), a.scale(), mc);
            case 13: return new BigDecimal(a.unscaledValue(), mc);
            case 14: return new BigDecimal(a.toString().toCharArray(), mc);
            case 15: return new BigDecimal("!123.45!".toCharArray(), 1, 6, mc);
            case 16: return new BigDecimal(-12345, mc);
            case 17: return new BigDecimal(999999999999L, mc);
            case 18: return new BigDecimal(0.1, mc);
            default: return a.ulp();
        }
    }

    public static void main(String[] args) {
        for (String row : new String[]{"-123.45 2.50", "2.00 3", "9999.9 0.1", "0.000 0",
                "1.2500 0.040", "1E+9 3.00", "10 0.00", "999999 999", "-0.005 -13",
                "1200.00 1.0", "93.4572345234567890123456 -0.000007", "1E-8 1E+4"}) {
            int split = row.indexOf(' ');
            BigDecimal a = new BigDecimal(row.substring(0, split));
            BigDecimal b = new BigDecimal(row.substring(split + 1));
            for (int p : new int[]{0, 1, 3, 9, 34}) for (RoundingMode mode : RoundingMode.values()) {
                MathContext mc = new MathContext(p, mode);
                StringBuilder out = new StringBuilder(row).append(' ').append(mc);
                for (int i = 0; i < 20; i++) {
                    out.append(" ");
                    try { out.append(evaluate(i, a, b, mc)); }
                    catch (ArithmeticException e) { out.append(e.getMessage()); }
                }
                System.out.println(out);
            }
        }
        BigDecimal tiny = new BigDecimal("1E-1000000000");
        System.out.println(BigDecimal.ONE.subtract(tiny, new MathContext(4, RoundingMode.DOWN)));
        System.out.println(BigDecimal.ONE.add(tiny, new MathContext(4, RoundingMode.CEILING)));
    }
}

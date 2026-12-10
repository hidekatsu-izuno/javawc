import java.math.BigDecimal;
import java.math.BigInteger;
import java.math.RoundingMode;

public final class BigDecimalDivideProbe {
    private static String exact(BigDecimal left, BigDecimal right) {
        try {
            BigDecimal result = left.divide(right);
            return result.unscaledValue() + ":" + result.scale();
        } catch (ArithmeticException rejected) {
            return rejected.getMessage();
        }
    }

    private static void divisionPair(BigDecimal left, BigDecimal right) {
        try {
            BigDecimal quotient = left.divideToIntegralValue(right);
            BigDecimal remainder = left.remainder(right);
            BigDecimal[] pair = left.divideAndRemainder(right);
            if (!pair[0].equals(quotient) || !pair[1].equals(remainder)
                    || left.compareTo(quotient.multiply(right).add(remainder)) != 0) {
                throw new AssertionError("inconsistent integral quotient");
            }
            System.out.println("pair=" + quotient.unscaledValue() + ":" + quotient.scale()
                + "/" + remainder.unscaledValue() + ":" + remainder.scale());
        } catch (ArithmeticException expected) {
            System.out.println("pair=" + expected.getMessage());
        }
    }

    @SuppressWarnings("deprecation")
    private static String divide(String left, String right, int scale, RoundingMode mode) {
        BigDecimal a = new BigDecimal(left);
        BigDecimal b = new BigDecimal(right);
        try {
            BigDecimal quotient = a.divide(b, scale, mode);
            if (!quotient.equals(a.divide(b, scale, mode.ordinal()))) throw new AssertionError(mode);
            return quotient.toString();
        } catch (ArithmeticException expected) {
            return expected.getMessage();
        }
    }

    @SuppressWarnings("deprecation")
    public static void main(String[] args) {
        for (RoundingMode mode : RoundingMode.values()) {
            System.out.println(mode + "=" + divide("5.00", "2", 0, mode)
                + "/" + divide("5", "-2.0", 0, mode) + "/" + divide("-5", "-2", 0, mode)
                + "/" + divide("7", "2", 0, mode) + "/" + divide("1", "3", 3, mode));
        }
        BigDecimal implicit = new BigDecimal("5.00");
        System.out.println("implicit=" + implicit.divide(new BigDecimal("3"), RoundingMode.DOWN)
            + "/" + implicit.divide(new BigDecimal("-3"), BigDecimal.ROUND_UP));
        System.out.println("exact=" + divide("0.5", "0.125", 4, RoundingMode.UNNECESSARY)
            + "/" + divide("0.00", "3", -2, RoundingMode.CEILING));
        System.out.println("wide=" + divide("9999999999999999999999999999", "3", 4, RoundingMode.UNNECESSARY)
            + "/" + divide("9999999999999999999999999999", "10000000000000000000000000000", 2,
                RoundingMode.HALF_UP));
        System.out.println("negativeScale=" + divide("14499", "1", -3, RoundingMode.HALF_UP)
            + "/" + divide("-1", "3", -2, RoundingMode.FLOOR));
        System.out.println("byZero=" + divide("0", "0", 2, RoundingMode.UP)
            + "/" + divide("1", "0", 2, RoundingMode.DOWN)
            + "/" + divide("999999999999999999999999", "0", 0, RoundingMode.DOWN));
        System.out.println("scaleLimits="
            + divide("1E-2147483647", "1E-2147483647", 1, RoundingMode.DOWN)
            + "/" + divide("1E+2147483647", "1E+2147483647", -2, RoundingMode.DOWN)
            + "/" + divide("1E-2147483647", "1", 0, RoundingMode.DOWN)
            + "/" + divide("0", "1E-2147483647", 2, RoundingMode.DOWN)
            + "/" + divide("1E+2147483647", "1", Integer.MAX_VALUE, RoundingMode.DOWN));
        try {
            BigDecimal.ONE.divide(null, -99);
        } catch (IllegalArgumentException expected) {
            System.out.println("invalidMode=" + expected.getMessage());
        }
        try {
            BigDecimal.ONE.divide(BigDecimal.ONE, 1, (RoundingMode) null);
        } catch (NullPointerException expected) {
            System.out.println("nullMode=" + expected.getClass().getName());
        }
        for (String[] pair : new String[][] {
            {"2.00", "2"}, {"1", "0.002"}, {"-1.20", "0.3"}, {"9", "-12"},
            {"100000000000000000000000", "40"}, {"0.00000", "2E+3"},
            {"0", "0"}, {"1", "0"}, {"100", "3"}
        }) {
            System.out.println("divide=" + exact(new BigDecimal(pair[0]), new BigDecimal(pair[1])));
        }
        System.out.println("powers=" + exact(BigDecimal.ONE, new BigDecimal(BigInteger.valueOf(2).pow(82)))
            + "/" + exact(BigDecimal.ONE, new BigDecimal(BigInteger.valueOf(5).pow(82))));
        System.out.println("boundary=" + exact(BigDecimal.valueOf(10, Integer.MAX_VALUE), BigDecimal.valueOf(2))
            + "/" + exact(BigDecimal.valueOf(1, Integer.MIN_VALUE), BigDecimal.valueOf(8, 1))
            + "/" + exact(BigDecimal.valueOf(0, Integer.MAX_VALUE), BigDecimal.valueOf(1, Integer.MIN_VALUE)));
        for (String[] pair : new String[][] {
            {"5", "2.0"}, {"-5", "2.0"}, {"5", "-2.0"}, {"-5", "-2.0"},
            {"1234.00", "1.0"}, {"1E+3", "1"}, {"1E+3", "2.0"}, {"99900", "33.0"},
            {"-0.01", "1000000.0"}, {"0.000", "2E+2"}, {"7E+9", "251"},
            {"10000000000000000000000000000000", "123456789012345678901.2345"},
            {"0", "0"}, {"-1", "0"}
        }) {
            divisionPair(new BigDecimal(pair[0]), new BigDecimal(pair[1]));
        }
        divisionPair(BigDecimal.valueOf(1, Integer.MIN_VALUE + 20), BigDecimal.ONE);
        divisionPair(BigDecimal.valueOf(0, 7), BigDecimal.valueOf(1, Integer.MIN_VALUE + 20));
    }
}

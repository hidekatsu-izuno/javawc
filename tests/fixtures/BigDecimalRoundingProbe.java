import java.math.BigDecimal;
import java.math.RoundingMode;

public final class BigDecimalRoundingProbe {
    @SuppressWarnings("deprecation")
    private static String scaled(String input, int scale, RoundingMode mode) {
        BigDecimal value = new BigDecimal(input);
        try {
            BigDecimal result = value.setScale(scale, mode);
            if (!result.equals(value.setScale(scale, mode.ordinal()))) throw new AssertionError(mode);
            return result.toString();
        } catch (ArithmeticException expected) {
            return expected.getMessage();
        }
    }

    @SuppressWarnings("deprecation")
    public static void main(String[] args) throws Exception {
        for (RoundingMode mode : RoundingMode.values()) {
            System.out.println(mode + "=" + scaled("2.50", 0, mode) + "/" + scaled("-2.50", 0, mode)
                + "/" + scaled("1.5001", 0, mode) + "/" + scaled("-0.0049", 1, mode));
            if (mode != RoundingMode.valueOf(mode.name()) || mode != RoundingMode.valueOf(mode.ordinal())) {
                throw new AssertionError(mode);
            }
        }
        System.out.println("exact=" + scaled("1.23000", 3, RoundingMode.UNNECESSARY)
            + "/" + scaled("0", -2, RoundingMode.UP));
        System.out.println("wide=" + scaled("9999999999999999999999999999.999", 0, RoundingMode.HALF_UP)
            + "/" + scaled("-9999999999999999999999999999.500", 0, RoundingMode.HALF_EVEN));
        System.out.println("negativeScale=" + scaled("2500000", -6, RoundingMode.HALF_EVEN)
            + "/" + scaled("2500001", -6, RoundingMode.HALF_EVEN)
            + "/" + scaled("2999999", -7, RoundingMode.HALF_UP));
        System.out.println("scaleLimits=" + scaled("1E-2147483647", -2, RoundingMode.CEILING)
            + "/" + scaled("1E-2147483647", 0, RoundingMode.CEILING)
            + "/" + scaled("0E-2147483647", -2, RoundingMode.CEILING));
        try {
            RoundingMode.valueOf(-1);
        } catch (IllegalArgumentException expected) {
            System.out.println("intMode=" + expected.getMessage());
        }
        try {
            BigDecimal.ONE.setScale(0, 8);
        } catch (IllegalArgumentException expected) {
            System.out.println("legacyMode=" + expected.getMessage());
        }
        try {
            BigDecimal.ONE.setScale(0, (RoundingMode) null);
        } catch (NullPointerException expected) {
            System.out.println("nullMode=" + expected.getClass().getName());
        }
        System.out.println("constant=" + BigDecimal.class.getField("ROUND_HALF_EVEN").getInt(null));
    }
}

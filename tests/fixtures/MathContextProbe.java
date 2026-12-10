import java.math.BigDecimal;
import java.math.MathContext;
import java.math.RoundingMode;

public final class MathContextProbe {
    public static void main(String[] args) {
        for (MathContext context : new MathContext[] {
                MathContext.UNLIMITED, MathContext.DECIMAL32, MathContext.DECIMAL64,
                MathContext.DECIMAL128, new MathContext(6),
                new MathContext("precision=+5 roundingMode=DOWN"),
                new MathContext("precision=１２３ roundingMode=HALF_UP")
        }) {
            int hash = context.hashCode() - 59 * context.getRoundingMode().hashCode();
            System.out.println(context + ":" + context.getPrecision() + ":"
                    + context.getRoundingMode() + ":" + hash + ":"
                    + context.equals(new MathContext(context.toString())) + ":"
                    + context.equals(null) + ":" + (context instanceof java.io.Serializable));
        }
        for (String input : new String[] {
                null, "", "precision= roundingMode=UP", "precision=4 roundingMode=up",
                "precision=-1 roundingMode=UP", "precision=-1 roundingMode=?",
                "precision=2147483648 roundingMode=DOWN", "precision=5  roundingMode=UP"
        }) {
            try {
                System.out.println(new MathContext(input));
            } catch (RuntimeException error) {
                System.out.println(error.getClass().getSimpleName() + ":" + error.getMessage());
            }
        }
        try {
            new MathContext(-1, null);
        } catch (IllegalArgumentException error) {
            System.out.println(error.getMessage());
        }
        try {
            new MathContext(4, null);
        } catch (NullPointerException error) {
            System.out.println(error.getMessage());
        }
        for (RoundingMode mode : RoundingMode.values()) {
            MathContext context = new MathContext(2, mode);
            System.out.println(mode + ":" + round("9.99", context) + ":"
                    + round("-9.95", context) + ":" + round("1.2500", context)
                    + ":" + round("0.0000", context) + ":" + round("1200", context)
                    + ":" + round("99999999999999999999999999", context));
        }
        BigDecimal decimal = new BigDecimal("5.00");
        System.out.println((decimal == decimal.round(MathContext.UNLIMITED)) + ":"
                + (decimal == decimal.plus(new MathContext(10))) + ":"
                + decimal.plus(new MathContext(2)));
        try {
            System.out.println(BigDecimal.valueOf(999, Integer.MIN_VALUE).round(new MathContext(2)));
        } catch (ArithmeticException error) {
            System.out.println(error.getMessage());
        }
    }

    private static String round(String value, MathContext context) {
        try {
            BigDecimal result = new BigDecimal(value).round(context);
            return result.unscaledValue() + "/" + result.scale();
        } catch (ArithmeticException error) {
            return error.getMessage();
        }
    }
}

import java.math.BigDecimal;
import java.math.BigInteger;

public final class BigDecimalProbe {
    private static void describe(BigDecimal value) {
        System.out.println(value + "|" + value.toPlainString() + "|" + value.toEngineeringString()
                + "|" + value.unscaledValue() + "|" + value.scale() + "|" + value.precision()
                + "|" + value.signum() + "|" + value.hashCode());
    }

    private static void error(String label, Runnable operation) {
        try {
            operation.run();
            System.out.println(label + " ok");
        } catch (NumberFormatException | ArithmeticException ex) {
            System.out.println(label + " " + ex.getClass().getSimpleName() + " " + ex.getMessage());
        } catch (NullPointerException | ClassCastException ex) {
            System.out.println(label + " " + ex.getClass().getSimpleName());
        }
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    public static void main(String[] args) {
        describe(new BigDecimal("+0001.2300E+2"));
        describe(new BigDecimal("-123456789012345678901234567890.12300"));
        describe(new BigDecimal("\u0661\u0662.\u0969\u096aE\u0662"));
        describe(new BigDecimal("-00.00"));
        describe(new BigDecimal("0E+5"));
        describe(new BigDecimal("0E-11"));
        describe(new BigDecimal("0.0000012345"));
        describe(new BigDecimal("0.00000012345"));
        describe(new BigDecimal("-12E+7"));
        describe(new BigDecimal("x+4.50y".toCharArray(), 1, 5));
        describe(new BigDecimal(".0140".toCharArray()));
        describe(new BigDecimal(new BigInteger("-98765432109876543210987654321"), -3));

        BigDecimal one = BigDecimal.valueOf(1L);
        BigDecimal oneScaled = new BigDecimal("1.00");
        Comparable<BigDecimal> cmp = one;
        System.out.println("compare " + cmp.compareTo(oneScaled) + " " + one.equals(oneScaled)
                + " " + oneScaled.equals(new BigDecimal("01.00")) + " " + one.equals(null)
                + " " + one.equals("1") + " " + (one.min(oneScaled) == one)
                + " " + (one.max(oneScaled) == one));
        System.out.println("constants " + (one == BigDecimal.ONE) + " "
                + (BigDecimal.valueOf(10L, 0) == BigDecimal.TEN) + " "
                + (BigDecimal.valueOf(0L) == BigDecimal.ZERO) + " "
                + (new BigDecimal("0.000").stripTrailingZeros() == BigDecimal.ZERO));
        try {
            Object two = BigDecimal.class.getField("TWO").get(null);
            System.out.println("two " + two + " " + (two == BigDecimal.valueOf(2)));
        } catch (ReflectiveOperationException ex) {
            System.out.println("two " + ex.getClass().getSimpleName());
        }
        System.out.println("order " + new BigDecimal("1E+2147483647").compareTo(one) + " "
                + new BigDecimal("-1000000000000000000.0001").compareTo(new BigDecimal("-1E18")) + " "
                + new BigDecimal("-10").compareTo(new BigDecimal("-3")) + " "
                + new BigDecimal("0E-2147483647").compareTo(BigDecimal.ZERO));
        error("bridge", () -> ((Comparable) one).compareTo("1"));
        error("null compare", () -> one.compareTo(null));

        BigDecimal a = new BigDecimal("12345678901234567890123456789.1250");
        BigDecimal b = BigDecimal.valueOf(-1742L, 3);
        System.out.println("operators " + a.add(b) + " " + a.subtract(b) + " " + a.multiply(b));
        System.out.println("unary " + b.abs() + " " + b.negate() + " " + (b.plus() == b)
                + " " + b.movePointLeft(2) + " " + b.movePointRight(8)
                + " " + b.scaleByPowerOfTen(8));
        BigDecimal preserved = new BigDecimal("1200.0000");
        System.out.println("scale " + preserved.stripTrailingZeros() + " " + preserved.setScale(-2)
                + " " + preserved.setScale(6) + " " + (preserved.setScale(4) == preserved)
                + " " + new BigDecimal(-123).movePointLeft(3)
                + " " + new BigDecimal(-123456789012L).movePointRight(1));
        System.out.println("extreme zero "
                + new BigDecimal("0E-2147483647").multiply(BigDecimal.valueOf(0, 2)) + " "
                + new BigDecimal("0E+2147483647").scaleByPowerOfTen(2));
        error("scale overflow", () -> new BigDecimal("1E+2147483647").scaleByPowerOfTen(2));
        error("scale underflow", () -> new BigDecimal("1E-2147483647").movePointLeft(1));
        error("requantize", () -> b.setScale(2));

        BigDecimal fractional = new BigDecimal("-100000000000000000000.999");
        Number n = new BigDecimal("18446744073709551617.7");
        System.out.println("integer " + fractional.toBigInteger() + " " + preserved.toBigIntegerExact()
                + " " + n.intValue() + " " + n.longValue() + " " + new BigDecimal("2E+222").longValue());
        System.out.println("exact " + new BigDecimal("-128.00").byteValueExact() + " "
                + new BigDecimal("32767.00").shortValueExact() + " "
                + new BigDecimal("-2147483648.000").intValueExact() + " "
                + new BigDecimal("-9223372036854775808.000").longValueExact());
        error("rounding required", () -> fractional.toBigIntegerExact());
        error("fractional long", () -> new BigDecimal("1.0001").longValueExact());
        error("byte range", () -> new BigDecimal("128.0").byteValueExact());
        error("long range", () -> new BigDecimal("9223372036854775808.0").longValueExact());
        System.out.println("double constructor " + new BigDecimal(0.1) + " " + new BigDecimal(-0.0)
                + " " + new BigDecimal(Double.MIN_VALUE).scale());
        System.out.println("double factory " + BigDecimal.valueOf(0.1) + " "
                + BigDecimal.valueOf(Double.MIN_VALUE) + " " + BigDecimal.valueOf(-0.0));
        System.out.println("binary bits "
                + Double.doubleToLongBits(new BigDecimal("0.100000000000000000001").doubleValue())
                + " " + Double.doubleToLongBits(new BigDecimal("-1E-10000").doubleValue())
                + " " + Float.floatToIntBits(new BigDecimal("0.1000000000001").floatValue())
                + " " + Float.floatToIntBits(new BigDecimal("1E10000").floatValue()));
        error("nonfinite constructor", () -> new BigDecimal(Double.NaN));
        error("nonfinite factory", () -> BigDecimal.valueOf(Double.POSITIVE_INFINITY));

        error("bad offset", () -> new BigDecimal("123".toCharArray(), 2, 2));
        error("empty", () -> new BigDecimal(""));
        error("bad digit", () -> new BigDecimal("1.a"));
        error("dot", () -> new BigDecimal("1.2.3"));
        error("exponent", () -> new BigDecimal("1e+"));
        error("missing coefficient", () -> new BigDecimal("."));
        error("null input", () -> new BigDecimal((BigInteger) null));
        error("exponent old limit", () -> System.out.println(new BigDecimal("1E+2147483648")));
        error("exponent out of range", () -> new BigDecimal("1E-2147483648"));
    }
}

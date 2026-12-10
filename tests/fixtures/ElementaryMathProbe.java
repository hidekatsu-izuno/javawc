public final class ElementaryMathProbe {
    private static void result(double value) {
        System.out.println(Long.toHexString(Double.doubleToLongBits(value)));
    }

    public static void main(String[] args) {
        result(Math.acos(0.5));
        result(Math.asin(0.5));
        result(Math.atan(0.5));
        result(Math.tan(0.5));
        result(Math.cosh(0.5));
        result(Math.sinh(0.5));
        result(Math.tanh(0.5));
        result(Math.exp(0.5));
        result(Math.expm1(0.5));
        result(Math.log(0.5));
        result(Math.log10(0.5));
        result(Math.log1p(0.5));
        result(Math.cbrt(0.5));
        result(Math.hypot(2.0, 7.0));

        result(Math.acos(2.0));
        result(Math.asin(-0.0));
        result(Math.atan(Double.NEGATIVE_INFINITY));
        result(Math.atan2(-0.0, -0.0));
        result(Math.atan2(0.0, -0.0));
        result(Math.atan2(Double.NEGATIVE_INFINITY, Double.POSITIVE_INFINITY));
        result(Math.atan2(0.0, 1.0));
        result(Math.hypot(Double.POSITIVE_INFINITY, Double.NaN));
        result(Math.sinh(-0.0));
        result(Math.tanh(Double.NEGATIVE_INFINITY));
        result(Math.exp(Double.NEGATIVE_INFINITY));
        result(Math.expm1(-0.0));
        result(Math.log(-0.0));
        result(Math.log10(-1.0));
        result(Math.log1p(-1.0));
        result(Math.cbrt(-0.0));
        result(Math.toDegrees(Double.MAX_VALUE / 100.0));
        result(Math.toRadians(Double.MIN_VALUE * 80.0));
        result(Math.toDegrees(0.9));
        result(Math.toRadians(11.25));
    }
}

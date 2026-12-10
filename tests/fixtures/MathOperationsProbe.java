import java.lang.reflect.Method;

public final class MathOperationsProbe {
    public static void main(String[] args) throws Exception {
        for (double value : new double[] {0.0, -0.0, 0.49999999999999994, 0.5, 0.5000000000000001,
                -0.49999999999999994, -0.5, -0.5000000000000001, 0x1.0p52, -0x1.0p52,
                Double.MAX_VALUE, -Double.MAX_VALUE, Double.NEGATIVE_INFINITY, Double.NaN}) {
            System.out.println(Math.round(value) + " " + StrictMath.round(value) + " "
                    + Math.round((float) value) + " " + StrictMath.round((float) value));
        }

        for (double value : new double[] {0.0, -0.0, 1, 2, 9, Double.MIN_VALUE, Double.POSITIVE_INFINITY, -1}) {
            double result = Math.sqrt(value);
            System.out.println(Double.doubleToLongBits(result) + " " + Double.doubleToLongBits(StrictMath.sqrt(value)));
        }
        System.out.println(Double.doubleToLongBits(Math.sin(-0.0)) + " " + Math.cos(0.0));
        System.out.println(Math.abs(Math.sin(1.0) - 0.8414709848078965) <= 1.2e-16);
        System.out.println(Math.abs(Math.cos(1.0) - 0.5403023058681398) <= 1.2e-16);
        System.out.println(Double.isNaN(Math.sin(Double.POSITIVE_INFINITY)) + " " + Double.isNaN(Math.cos(Double.NaN)));
        for (double value : new double[] {-2.5, -1.5, -0.3, 0.5, 1.5, 2.5, Double.POSITIVE_INFINITY}) {
            System.out.println(Math.floor(value) + " " + Math.ceil(value) + " " + StrictMath.rint(value));
        }

        product("multiplyHigh");
        product("unsignedMultiplyHigh");
        fused();
    }

    private static void product(String name) throws Exception {
        try {
            Method math = Math.class.getMethod(name, long.class, long.class);
            Method strict = StrictMath.class.getMethod(name, long.class, long.class);
            long hash = 0;
            for (long a : new long[] {0, 1, -1, Long.MIN_VALUE, Long.MAX_VALUE, 0x11223344aabbccddL}) {
                for (long b : new long[] {0, 1, -1, 0xffffffffL, Long.MIN_VALUE, Long.MAX_VALUE, 0x8877665544332211L}) {
                    long high = (Long) math.invoke(null, a, b);
                    hash = hash * 31 + high;
                    if (high != (Long) strict.invoke(null, a, b)) {
                        throw new AssertionError(name);
                    }
                }
            }
            System.out.println(name + " " + hash);
        } catch (NoSuchMethodException unavailable) {
            System.out.println(name + " unavailable");
        }
    }

    private static void fused() throws Exception {
        try {
            Method doubles = Math.class.getMethod("fma", double.class, double.class, double.class);
            Method floats = StrictMath.class.getMethod("fma", float.class, float.class, float.class);
            System.out.println(doubles.invoke(null, 1.0 + 0x1.0p-27, 1.0 - 0x1.0p-27, -1.0));
            System.out.println(floats.invoke(null, 1.0f + 0x1.0p-13f, 1.0f - 0x1.0p-13f, -1.0f));
            System.out.println(doubles.invoke(null, 0.0, Double.POSITIVE_INFINITY, 1.0));
        } catch (NoSuchMethodException unavailable) {
            System.out.println("fma unavailable");
        }
    }
}

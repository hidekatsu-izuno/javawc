public class FloatingPointProbe {
    private static void parse(String input) {
        try {
            System.out.println(Integer.toHexString(Float.floatToRawIntBits(Float.parseFloat(input))));
            System.out.println(Long.toHexString(Double.doubleToRawLongBits(Double.parseDouble(input))));
        } catch (NumberFormatException invalid) {
            System.out.println(invalid.getMessage());
        }
    }

    private static void remainder(double left, double right) {
        double wide = left % right;
        float narrow = (float) left % (float) right;
        System.out.println(Long.toHexString(Double.doubleToLongBits(wide)) + ":"
                + Integer.toHexString(Float.floatToIntBits(narrow)));
    }

    private static void power(double base, double exponent) {
        System.out.println(Long.toHexString(Double.doubleToLongBits(Math.pow(base, exponent))));
    }

    public static void main(String[] args) {
        for (String input : new String[] {
                " \t-0.0d\n", "-NaN", "+Infinity", "1.4012984643248170709e-45",
                "1.000000059604644775390625000001", "0x1.000001p0",
                "0x1.00000100000000000000000001p0", "0x1.00000000000008p0",
                "0x1.0000000000000800000001p0", "0x1p-150", "0x1.001p-150",
                "0x1p-1075", "0x1.001p-1075", "-0x2p-2147483648",
                "0x1.ffffffp127", "0x1.fffffffffffff8p1023", "0x1p+2147483648",
                " \t1e+\n", "0x1p", "0xff", "1_0", "1.0\u00a0", "", " \t\n", "1.2.3", "0x1.2.3p0"
        }) {
            parse(input);
        }
        try {
            Float.parseFloat(null);
        } catch (NullPointerException expected) {
            System.out.println("null rejected");
        }

        System.out.println(Math.max(Integer.MIN_VALUE, -7));
        System.out.println(Math.min(Long.MIN_VALUE, Long.MAX_VALUE));
        System.out.println(Math.max(Long.MIN_VALUE, Long.MAX_VALUE));
        System.out.println(Float.floatToRawIntBits(Math.min(0.0f, -0.0f)));
        System.out.println(Double.doubleToRawLongBits(Math.max(-0.0, 0.0)));
        System.out.println(Math.min(Double.NaN, 1.0) != Math.min(Double.NaN, 1.0));
        remainder(10.5, 4);
        remainder(-10.5, 4);
        remainder(10.5, -4);
        remainder(-8, 4);
        remainder(-0.0, 4);
        remainder(0.0, -4);
        remainder(1, 0);
        remainder(-8, -0.0);
        remainder(Double.POSITIVE_INFINITY, 8);
        remainder(1.5, Double.NEGATIVE_INFINITY);
        remainder(Double.NaN, 4);
        remainder(4, Double.NaN);
        remainder(0x1.fffffep127, 0x1.8p-149);
        remainder(Double.MAX_VALUE, 0x1.8p-1073);
        power(-2.0, 31.0);
        power(16.0, -0.5);
        power(-2.0, 0.5);
        power(1.0, Double.POSITIVE_INFINITY);
        power(-1.0, Double.NEGATIVE_INFINITY);
        power(Double.NaN, -0.0);
        power(1.0, Double.NaN);
        power(-0.0, -3.0);
        power(-0.0, 2.0);
        power(Double.NEGATIVE_INFINITY, -3.0);
        power(2.0, -1074.0);
        power(2.0, -1075.0);
        power(10.0, 9.0);
    }
}

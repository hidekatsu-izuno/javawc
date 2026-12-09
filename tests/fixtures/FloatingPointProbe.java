public class FloatingPointProbe {
    private static void parse(String input) {
        try {
            System.out.println(Integer.toHexString(Float.floatToRawIntBits(Float.parseFloat(input))));
            System.out.println(Long.toHexString(Double.doubleToRawLongBits(Double.parseDouble(input))));
        } catch (NumberFormatException invalid) {
            System.out.println(invalid.getMessage());
        }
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
    }
}

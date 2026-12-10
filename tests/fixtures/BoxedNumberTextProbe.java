public class BoxedNumberTextProbe {
    public static void main(String[] args) throws Exception {
        for (String text : new String[] {"-0.0", " 0x1.8p1 ", "NaN", "-Infinity", "1.000000059604644775390625",
                                         "3.4028236e38", "1e-324", "bad", "", null}) {
            run("double/" + text, () -> "0x" + Long.toHexString(Double.doubleToRawLongBits(Double.valueOf(text))));
            run("float/" + text, () -> "0x" + Integer.toHexString(Float.floatToRawIntBits(Float.valueOf(text))));
        }
        for (String text : new String[] {"127", "-128", "2147483648", "9223372036854775807", "１２", " 3", null}) {
            run("int/" + text, () -> Integer.valueOf(text).toString());
            run("long/" + text, () -> Long.valueOf(text).toString());
        }
        for (int radix : new int[] {1, 2, 16, 36, 37}) {
            run("int/radix/" + radix, () -> Integer.valueOf("-7f", radix).toString());
            run("long/radix/" + radix, () -> Long.valueOf("-7f", radix).toString());
        }
        System.out.println("cached=" + (Integer.valueOf("7f", 16) == Integer.valueOf(127))
                           + "/" + (Long.valueOf("-80", 16) == Long.valueOf(-128L)));
        System.out.println("fresh=" + (Double.valueOf("1.0") != Double.valueOf("1.0"))
                           + "/" + (Float.valueOf("1.0") != Float.valueOf("1.0")));
        System.out.println(Double.class.getMethod("valueOf", String.class).invoke(null, "12.25"));
        System.out.println(Integer.class.getMethod("valueOf", String.class, int.class).invoke(null, "ff", 16));
    }

    private static void run(String name, Result action) {
        try {
            System.out.println(name + "=" + action.get());
        } catch (RuntimeException exception) {
            System.out.println(name + " -> " + exception.getClass().getSimpleName() + ":" + exception.getMessage());
        }
    }

    interface Result {
        String get();
    }
}

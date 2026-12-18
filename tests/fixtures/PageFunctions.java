package fixture;

public final class PageFunctions {
    private PageFunctions() {}
    public static String mark(String value, int count) {
        return (value == null ? "null" : "[" + value + "]") + count;
    }
    public static String mark(String value) { return "wrong overload"; }
    public static int units(String value) { return value == null ? -1 : value.length(); }
    public static boolean present(Object value) { return value != null; }
    public static long twice(long value) { return value * 2; }
    public static double plus(long left, double right) { return left + right; }
    public static String missing() { return null; }
    public static byte small(byte value) { return value; }
    public static short medium(short value) { return value; }
    public static char first(char value) { return value; }
    public static int glyph(char value) { return value; }
    public static float real(float value) { return value; }
    public static String boxed(Integer value) { return value == null ? "absent" : "integer=" + value; }
    public static java.math.BigDecimal decimal(java.math.BigDecimal value) { return value; }
    public static String[] pair(String a, String b) { return new String[]{a, b}; }
    public static String joined(String[] values) {
        return values == null ? "absent" : java.util.Arrays.toString(values);
    }
    public static String rounding(java.math.RoundingMode value) { return value == null ? "absent" : value.name(); }
}

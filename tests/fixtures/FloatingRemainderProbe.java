public class FloatingRemainderProbe {
    static int rem(float x, float y) { return Float.floatToIntBits(x % y); }
    static long rem(double x, double y) { return Double.doubleToLongBits(x % y); }
    static long step(long x) { return x * 6364136223846793005L + 1442695040888963407L; }

    public static void main(String[] args) {
        float[] fs = {0f, -0f, 1f, -1f, Float.MIN_VALUE, -Float.MIN_VALUE, Float.MIN_NORMAL,
            Float.intBitsToFloat(0x7fffff), Float.MAX_VALUE, -Float.MAX_VALUE,
            Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY, Float.NaN, 3f, -0.125f};
        double[] ds = {0d, -0d, 1d, -1d, Double.MIN_VALUE, -Double.MIN_VALUE, Double.MIN_NORMAL,
            Double.longBitsToDouble(0xfffffffffffffL), Double.MAX_VALUE, -Double.MAX_VALUE,
            Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY, Double.NaN, 3d, -0.125d};
        for (float x : fs) for (float y : fs) System.out.println(rem(x, y));
        for (double x : ds) for (double y : ds) System.out.println(rem(x, y));
        long state = 1234567;
        for (int group = 0; group < 100; group++) {
            long hash = 0;
            for (int i = 0; i < 1000; i++) {
                long x = state = step(state);
                long y = state = step(state);
                hash = 31 * hash + rem(Double.longBitsToDouble(x), Double.longBitsToDouble(y));
                hash = 31 * hash + rem(Float.intBitsToFloat((int)(x >>> 32)), Float.intBitsToFloat((int)(y >>> 32)));
            }
            System.out.println(hash);
        }
    }
}

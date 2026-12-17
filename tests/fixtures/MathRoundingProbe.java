public class MathRoundingProbe {
    static void bits(double d) { System.out.println(Double.doubleToLongBits(d)); }
    static void cubeRoot(double x) {
        bits(StrictMath.cbrt(x));
        double y = Math.cbrt(x);
        if (x == 0 || !Double.isFinite(x)) {
            bits(y);
        } else {
            System.out.println("cbrt " + Double.doubleToLongBits(x) + " " + Double.doubleToLongBits(y));
        }
    }
    static void logs(double x) {
        bits(StrictMath.log10(x));
        bits(StrictMath.log1p(x));
        bits(Math.log1p(x));
    }
    static void run(double d) {
        bits(StrictMath.sin(d));
        bits(StrictMath.cos(d));
        bits(StrictMath.tan(d));
        bits(StrictMath.atan(d));
        bits(StrictMath.acos(d));
        bits(StrictMath.asin(d));
        bits(StrictMath.sinh(d));
        bits(StrictMath.cosh(d));
        bits(StrictMath.tanh(d));
        bits(StrictMath.exp(d));
        bits(StrictMath.expm1(d));
        bits(StrictMath.log(d));
        bits(StrictMath.log10(d));
        bits(StrictMath.log1p(d));
        bits(StrictMath.cbrt(d));
        bits(StrictMath.pow(d, 2));
        bits(StrictMath.toDegrees(d));
        bits(StrictMath.toRadians(d));
    }
    public static void main(String[] args) {
        for (int x : new int[]{Integer.MIN_VALUE, -5, 0, 5, Integer.MAX_VALUE}) {
            for (int y : new int[]{-2, -1, 2, Integer.MAX_VALUE}) {
                System.out.println(Math.floorDiv(x, y));
                System.out.println(StrictMath.floorMod(x, y));
                Modern.integer(x, y);
            }
        }
        for (long x : new long[]{Long.MIN_VALUE, -13, 15, Long.MAX_VALUE}) {
            for (long y : new long[]{-1, 4, -7, Long.MIN_VALUE}) {
                System.out.println(StrictMath.floorDiv(x, y));
                System.out.println(Math.floorMod(x, y));
                Modern.wide(x, y);
            }
        }
        try { Math.floorMod(2, 0); } catch (ArithmeticException e) { System.out.println(e.getMessage()); }
        for (int n : new int[]{Integer.MIN_VALUE, -1074, -149, -1, 0, 30, 1024, Integer.MAX_VALUE}) {
            bits(Math.scalb(-1.5, n));
            bits(StrictMath.scalb(1.25f, n));
        }
        for (double x : new double[]{-7, -4, -0.0, 1, 3, 5, 7, Double.NaN}) {
            bits(Math.IEEEremainder(x, 2));
            bits(StrictMath.IEEEremainder(x, 0));
        }
        run(-0.0);
        run(Double.POSITIVE_INFINITY);
        for (double x : new double[]{0.0, Double.MIN_VALUE, Math.nextDown(Double.MIN_NORMAL),
                Double.MIN_NORMAL, 0.1, 1, 2, 3, Math.nextDown(8.0), 8, Math.nextUp(8.0),
                10, 27, 125, Double.MAX_VALUE, Double.NEGATIVE_INFINITY, Double.NaN}) {
            cubeRoot(x);
            cubeRoot(-x);
        }
        bits(StrictMath.atan2(-0.0, -1));
        bits(StrictMath.hypot(3, 4));
        for (double x : new double[]{Double.MIN_VALUE, Double.MIN_NORMAL, 1e-180, 0.1, 1,
                Math.nextUp(2.0), 1e180, Double.MAX_VALUE, Double.POSITIVE_INFINITY, Double.NaN}) {
            for (double y : new double[]{-0.0, x * 0.37, x * 0.97, x, Double.NaN}) {
                bits(Math.hypot(-x, y));
                bits(StrictMath.hypot(y, -x));
            }
        }
        bits(StrictMath.pow(1, Double.NaN));
        bits(StrictMath.log(1.5));
        for (double x : new double[]{Double.MIN_VALUE, 0x1p-28, 0.1, 0x1.62e43p-2, 0.5,
                Math.nextDown(1.0), 1, 2, Math.nextDown(22.0), 22, 709, 710,
                0x1.633ce8fb9f87dp9, 0x1.633ce8fb9f87ep9, 711, Double.NaN}) {
            bits(StrictMath.sinh(x));
            bits(Math.sinh(-x));
            bits(StrictMath.cosh(x));
            bits(Math.cosh(-x));
        }
        for (double x : new double[]{Double.MIN_VALUE, 0x1p-55, 0.1, 0.5, Math.nextDown(1.0),
                1.0, Math.nextUp(1.0), 3.7, 19, Math.nextDown(22.0), 22, Double.MAX_VALUE,
                Double.POSITIVE_INFINITY, Double.NaN}) {
            bits(StrictMath.tanh(x));
            bits(Math.tanh(-x));
        }
        for (double x : new double[]{Double.NEGATIVE_INFINITY, Math.nextDown(-1.0), -1.0,
                Math.nextUp(-1.0), -0.5, -0.2928932188134524, -0.0, 0.0, Double.MIN_VALUE,
                Math.nextDown(Double.MIN_NORMAL), Double.MIN_NORMAL, 0x1p-54, 0x1p-29,
                0.1, 0.4142135623730951, Math.nextDown(1.0), 1, Math.nextUp(1.0), 3, 10,
                Math.nextDown(0x1p53), 0x1p53, Double.MAX_VALUE, Double.POSITIVE_INFINITY,
                Double.NaN}) {
            logs(x);
        }
        for (int i = 1; i <= 128; i++) {
            logs(i / 37.0);
            logs(-i / 129.0);
            logs(Math.scalb(1.125, 16 * i - 1025));
        }
        Modern.check();
    }
}

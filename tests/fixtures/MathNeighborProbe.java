public final class MathNeighborProbe {
    public static void main(String[] args) {
        for (long bits : new long[]{
                 0L, Long.MIN_VALUE, 1L, Long.MIN_VALUE | 1L,
                 0x000fffffffffffffL, 0x0010000000000000L,
                 0x0340000000000000L, 0x0350000000000000L,
                 0x3ff0000000000000L, 0xbff0000000000000L,
                 0x7fefffffffffffffL, 0xffefffffffffffffL,
                 0x7ff0000000000000L, 0xfff0000000000000L,
                 0x7ff8000000012345L, 0xfff8000000000001L
        }) {
            double value = Double.longBitsToDouble(bits);
            print(Math.nextUp(value), Math.nextDown(value));
            print(StrictMath.nextUp(value), StrictMath.nextDown(value));
            print(Math.nextAfter(value, Double.POSITIVE_INFINITY),
                  StrictMath.nextAfter(value, Double.NEGATIVE_INFINITY));
            print(Math.ulp(value), StrictMath.ulp(value));
            System.out.println(Math.getExponent(value) + ":" + StrictMath.getExponent(value));
            print(Math.signum(value), StrictMath.signum(value));
            print(Math.copySign(2.0, value), StrictMath.copySign(2.0, value));
        }
        for (int bits : new int[]{
                 0, Integer.MIN_VALUE, 1, Integer.MIN_VALUE | 1,
                 0x007fffff, 0x00800000, 0x3f800000, 0xbf800000,
                 0x0b800000, 0x0c000000,
                 0x7f7fffff, 0xff7fffff, 0x7f800000, 0xff800000,
                 0x7fc12345, 0xffc00001
        }) {
            float value = Float.intBitsToFloat(bits);
            print(Math.nextUp(value), Math.nextDown(value));
            print(StrictMath.nextUp(value), StrictMath.nextDown(value));
            print(Math.nextAfter(value, Double.POSITIVE_INFINITY),
                  StrictMath.nextAfter(value, Double.NEGATIVE_INFINITY));
            print(Math.ulp(value), StrictMath.ulp(value));
            System.out.println(Math.getExponent(value) + ":" + StrictMath.getExponent(value));
            print(Math.signum(value), StrictMath.signum(value));
            print(Math.copySign(2.0f, value), StrictMath.copySign(2.0f, value));
        }
        print(Math.nextAfter(-0.0, 0.0), StrictMath.nextAfter(0.0, -0.0));
        print(Math.nextAfter(-0.0f, 0.0), StrictMath.nextAfter(0.0f, -0.0));
        print(Math.nextAfter(1.0f, 1.0 + 0x1.0p-52), StrictMath.nextAfter(1.0f, 1.0 - 0x1.0p-53));
        print(Math.nextAfter(0.0f, Double.MIN_VALUE), StrictMath.nextAfter(0.0f, -Double.MIN_VALUE));
    }

    private static void print(double up, double down) {
        System.out.println(Long.toHexString(Double.doubleToRawLongBits(up)) + ":" +
                           Long.toHexString(Double.doubleToRawLongBits(down)));
    }

    private static void print(float up, float down) {
        System.out.println(Integer.toHexString(Float.floatToRawIntBits(up)) + ":" +
                           Integer.toHexString(Float.floatToRawIntBits(down)));
    }
}

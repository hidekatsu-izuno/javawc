import java.util.Arrays;
import java.util.Random;
import java.util.random.RandomGenerator;

public class RandomRangeProbe {
    static class Source implements RandomGenerator {
        Random random = new Random(42);
        int draws;
        @Override public long nextLong() {
            draws++;
            return random.nextLong();
        }
    }

    static void floating(RandomGenerator rng, float lower, float upper) {
        try {
            System.out.println(Float.floatToRawIntBits(rng.nextFloat(lower, upper)));
        } catch (IllegalArgumentException e) {
            System.out.println(e);
        }
    }

    static void floating(RandomGenerator rng, double lower, double upper) {
        try {
            System.out.println(Double.doubleToRawLongBits(rng.nextDouble(lower, upper)));
        } catch (IllegalArgumentException e) {
            System.out.println(e);
        }
    }

    static void check(RandomGenerator rng) {
        for (int i = 0; i < 20; i++) {
            byte[] bytes = new byte[i];
            rng.nextBytes(bytes);
            System.out.println(Arrays.toString(bytes));
            System.out.println(rng.nextInt(-77, 51) + " " + rng.nextInt(-1, 1073741824)
                    + " " + rng.nextInt(Integer.MIN_VALUE, 0)
                    + " " + rng.nextInt(Integer.MIN_VALUE, Integer.MAX_VALUE));
            System.out.println(rng.nextLong(1) + " " + rng.nextLong(256) + " " + rng.nextLong(99)
                    + " " + rng.nextLong(-5, 1L << 62) + " " + rng.nextLong(Long.MIN_VALUE, 0)
                    + " " + rng.nextLong(-1, Long.MAX_VALUE)
                    + " " + rng.nextLong(Long.MIN_VALUE, Long.MAX_VALUE));
            System.out.println(Float.floatToRawIntBits(rng.nextFloat(34.7f)) + " "
                    + Double.doubleToRawLongBits(rng.nextDouble(0.03)));
            floating(rng, -1.1f, 3.7f);
            floating(rng, -170.0, -20.0);
            floating(rng, -Float.MAX_VALUE, Float.MAX_VALUE);
            floating(rng, -Double.MAX_VALUE, Double.MAX_VALUE);
        }
        for (float bound : new float[]{0, -1, Float.NaN, Float.POSITIVE_INFINITY}) {
            try { System.out.println(rng.nextFloat(bound)); }
            catch (IllegalArgumentException e) { System.out.println(e); }
            try { System.out.println(rng.nextDouble(bound)); }
            catch (IllegalArgumentException e) { System.out.println(e); }
            floating(rng, 1f, bound);
            floating(rng, 1.0, bound);
        }
        try { rng.nextBytes(null); }
        catch (NullPointerException e) { System.out.println("null bytes"); }
        try { rng.nextLong(-1); }
        catch (IllegalArgumentException e) { System.out.println(e); }
        try { rng.nextLong(12, 12); }
        catch (IllegalArgumentException e) { System.out.println(e); }
        try { rng.nextInt(1, -1); }
        catch (IllegalArgumentException e) { System.out.println(e); }
        System.out.println("next " + rng.nextLong());
    }

    public static void main(String[] args) {
        Source source = new Source();
        check(new Random(42));
        check(source);
        System.out.println("draws " + source.draws);
        RandomGenerator high = () -> -1L;
        floating(high, -1.0000001f, -1f);
        floating(high, -1.0000000000000002, -1.0);
        floating(high, -Double.MIN_VALUE, 0.0);
        System.out.println(Double.doubleToRawLongBits(high.nextDouble(Double.MIN_VALUE)));
        System.out.println(Float.floatToRawIntBits(high.nextFloat(Float.MIN_VALUE)));
        Random inherited = new Random(17);
        System.out.println(inherited.nextLong(13) + " " + inherited.nextInt(7, 15));
    }
}

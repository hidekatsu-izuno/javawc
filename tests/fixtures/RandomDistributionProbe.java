import java.util.Random;
import java.util.SplittableRandom;
import java.util.random.RandomGenerator;

public class RandomDistributionProbe {
    static class Source implements RandomGenerator {
        final Random source = new Random(789);
        int calls;
        public long nextLong() {
            calls++;
            return source.nextLong();
        }
    }

    static void check(RandomGenerator rng) {
        try {
            rng.nextGaussian(3, -1);
            throw new AssertionError("negative deviation");
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(rng.nextGaussian(-3, -0.0));
        System.out.println(Double.isNaN(rng.nextGaussian(0, Double.NaN)));
        long hash = 1;
        for (int i = 0; i < 32768; i++) {
            hash = 31 * hash + Double.doubleToRawLongBits(rng.nextGaussian());
            hash = 31 * hash + Double.doubleToRawLongBits(rng.nextGaussian(-10, 2.5));
            hash = 31 * hash + Double.doubleToRawLongBits(rng.nextExponential());
            if ((i & 4095) == 4095) System.out.println(i + " " + hash);
        }
        System.out.println(rng.nextLong());
    }

    public static void main(String[] args) {
        Source source = new Source();
        check(source);
        System.out.println(source.calls);
        check(new Random(42));
        check(new SplittableRandom(123));
    }
}

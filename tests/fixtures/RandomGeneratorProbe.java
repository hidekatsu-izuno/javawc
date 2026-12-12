import java.util.Random;
import java.util.random.RandomGenerator;

public class RandomGeneratorProbe {
    public static class Source implements RandomGenerator {
        private final Random random = new Random(73);
        @Override public long nextLong() { return random.nextLong(); }
    }

    public static void main(String[] args) {
        for (RandomGenerator rng : new RandomGenerator[]{new Random(73), new Source()}) {
            for (int bound : new int[]{1, 2, 3, 16, 99, 1073741825, Integer.MAX_VALUE}) {
                System.out.println(rng.nextInt() + "/" + rng.nextBoolean() + "/"
                        + Float.floatToIntBits(rng.nextFloat()) + "/" + Double.doubleToLongBits(rng.nextDouble()));
                for (int i = 0; i < 10; i++) System.out.println(rng.nextInt(bound));
            }
            try {
                rng.nextInt(0);
            } catch (IllegalArgumentException expected) {
                System.out.println(expected);
            }
        }
    }
}

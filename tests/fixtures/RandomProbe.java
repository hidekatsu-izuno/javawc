import java.security.SecureRandom;
import java.util.Arrays;
import java.util.Random;

public final class RandomProbe {
    private static final class Hook extends Random {
        static int seedCalls;
        int draws;

        Hook() {
            super(17);
        }

        @Override public synchronized void setSeed(long seed) {
            seedCalls++;
            super.setSeed(seed + 1);
        }

        @Override protected int next(int bits) {
            draws++;
            return super.next(bits);
        }
    }

    public static void main(String[] args) throws Exception {
        for (long seed : new long[] {0, 1, -1, 42, Long.MIN_VALUE, Long.MAX_VALUE}) {
            Random random = new Random(seed);
            System.out.println(seed + ":" + random.nextInt() + ":" + random.nextLong()
                    + ":" + random.nextBoolean() + ":" + Float.floatToIntBits(random.nextFloat())
                    + ":" + Double.doubleToLongBits(random.nextDouble()));
            System.out.println(random.nextInt(1) + ":" + random.nextInt(1024) + ":"
                    + random.nextInt(1_073_741_825) + ":" + random.nextInt(Integer.MAX_VALUE));
            byte[] bytes = new byte[13];
            random.nextBytes(bytes);
            System.out.println(Arrays.toString(bytes));
            for (int i = 0; i < 4; i++) {
                System.out.println(Long.toHexString(Double.doubleToLongBits(random.nextGaussian())));
            }
            random.setSeed(seed);
            System.out.println(random.nextInt() == new Random(seed).nextInt());
        }
        Random random = new Random(139);
        double cached = random.nextGaussian();
        random.setSeed(139);
        System.out.println(cached == random.nextGaussian());
        try {
            random.nextInt(0);
        } catch (IllegalArgumentException error) {
            System.out.println(error.getMessage());
        }
        Random actual = new Hook();
        Random expected = new Random(18);
        System.out.println((actual.nextLong() == expected.nextLong()) + ":"
                + (actual.nextInt() == expected.nextInt()) + ":" + Hook.seedCalls + ":"
                + ((Hook) actual).draws);
        Random secure = SecureRandom.getInstance("SHA1PRNG");
        System.out.println((secure instanceof SecureRandom) + ":" + (secure.nextInt(1) == 0)
                + ":" + (secure.nextDouble() >= 0));
        System.out.println(new Random().nextInt(1));
    }
}

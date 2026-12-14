import java.util.random.RandomGenerator;
import java.util.random.RandomGenerator.ArbitrarilyJumpableGenerator;
import java.util.random.RandomGenerator.JumpableGenerator;
import java.util.random.RandomGenerator.LeapableGenerator;
import java.util.random.RandomGenerator.SplittableGenerator;
import java.util.random.RandomGenerator.StreamableGenerator;
import java.util.random.RandomGeneratorFactory;

public class XoshiroProbe {
    private static void draw(RandomGenerator generator) {
        System.out.println(generator.nextLong());
        System.out.println(generator.nextInt());
        System.out.println(generator.nextLong());
    }

    private static void exercise(LeapableGenerator generator) {
        draw(generator);
        LeapableGenerator copy = generator.copy();
        JumpableGenerator jumpable = generator;
        JumpableGenerator other = jumpable.copy();
        System.out.println(copy != generator && other != copy && other != generator);
        generator.jump();
        draw(generator);
        draw(other);
        copy.leap();
        draw(copy);
        draw(generator.copyAndJump());
        draw(generator);
        draw(copy.copyAndLeap());
        draw(copy);
    }

    private static void check(String name, int width) {
        RandomGeneratorFactory<LeapableGenerator> factory = RandomGeneratorFactory.of(name);
        System.out.println(factory.name());
        System.out.println(factory.isJumpable());
        System.out.println(factory.isLeapable());
        System.out.println(factory.isArbitrarilyJumpable());
        System.out.println(factory.isSplittable());
        System.out.println(factory.isStreamable());
        System.out.println(JumpableGenerator.of(name).getClass().getName());
        System.out.println(LeapableGenerator.of(name).getClass().getName());
        System.out.println(StreamableGenerator.of(name).getClass().getName());
        try {
            System.out.println(ArbitrarilyJumpableGenerator.of(name));
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            System.out.println(SplittableGenerator.of(name));
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        LeapableGenerator generator = factory.create(42L);
        System.out.println(Double.doubleToLongBits(generator.jumpDistance()));
        System.out.println(Double.doubleToLongBits(generator.leapDistance()));
        for (long seed : new long[] {0, -1, Long.MIN_VALUE, Long.MAX_VALUE, 0x6a09e667f3bcc909L}) {
            exercise(factory.create(seed));
        }

        for (int length : new int[] {0, 1, 7, 8, 9, 15, 16, 17, 23, 24, 25, 31, 32, 33, 40}) {
            byte[] seed = new byte[length];
            for (int i = 0; i < length; i++) seed[i] = (byte) (193 + 53 * i);
            draw(factory.create(seed));
        }
        // An all-zero state needs repair. A single bit in any state word must survive.
        byte[] sparse = new byte[width];
        exercise(factory.create(sparse));
        for (int i = 7; i < width; i += 8) {
            sparse[i] = 1;
            exercise(factory.create(sparse));
            sparse[i] = 0;
        }

        generator.jumps(3).forEach(XoshiroProbe::draw);
        generator.leaps().limit(3).forEach(XoshiroProbe::draw);
        generator.rngs(2).forEach(XoshiroProbe::draw);
        draw(generator);
    }

    public static void main(String[] args) {
        check("Xoroshiro128PlusPlus", 16);
        check("Xoshiro256PlusPlus", 32);
    }
}

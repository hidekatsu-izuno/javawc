import java.util.random.RandomGenerator;
import java.util.random.RandomGenerator.ArbitrarilyJumpableGenerator;
import java.util.random.RandomGenerator.JumpableGenerator;
import java.util.random.RandomGenerator.LeapableGenerator;
import java.util.stream.Stream;

public class ArbitraryJumpProbe implements ArbitrarilyJumpableGenerator {
    private long state;

    ArbitraryJumpProbe(long start) { state = start; }
    public long nextLong() { return state++; }
    public ArbitrarilyJumpableGenerator copy() { return new ArbitraryJumpProbe(state); }
    public double jumpDistance() { return 7; }
    public double leapDistance() { return 32; }
    public void jumpPowerOfTwo(int power) { state += 1L << power; }
    public void jump(double step) { state += (long) step; }

    static void print(RandomGenerator generator) {
        System.out.println(generator.nextLong());
    }

    public static void main(String[] args) throws Exception {
        ArbitrarilyJumpableGenerator source = new ArbitraryJumpProbe(10);
        JumpableGenerator jumpable = source;
        LeapableGenerator leapable = source;
        print(jumpable.copy());
        print(leapable.copy());
        print(source.copyAndJump(12));
        print(source.copyAndJump());
        print(source.copyAndLeap());
        source.jumpPowerOfTwo(3);
        Stream<ArbitrarilyJumpableGenerator> lazy = source.jumps(3L, 19.0);
        print(source);
        lazy.forEach(ArbitraryJumpProbe::print);
        source.jumps(4.0).limit(2).forEach(ArbitraryJumpProbe::print);
        source.rngs().limit(2).forEach(ArbitraryJumpProbe::print);
        source.leaps(3).forEach(ArbitraryJumpProbe::print);
        source.jumps(0L).forEach(ArbitraryJumpProbe::print);
        try {
            source.jumps(-1L, 3.0);
        } catch (IllegalArgumentException expected) {
            System.out.println("negative size");
        }
        print(source);
        System.out.println(ArbitrarilyJumpableGenerator.class
                .getMethod("jumps", long.class, double.class).getGenericReturnType().getTypeName());
    }
}

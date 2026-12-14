import java.util.SplittableRandom;
import java.util.Arrays;

public class SplittableRandomProbe {
    static void draw(SplittableRandom r) {
        System.out.println(r.nextLong() + "/" + r.nextInt() + "/" + r.nextBoolean());
        System.out.println(r.nextInt(8) + "/" + r.nextInt(10001) + "/" + r.nextInt(-9, 7));
        System.out.println(r.nextLong(32) + "/" + r.nextLong(12345678910L) + "/" + r.nextLong(-34, 56));
        System.out.println(r.nextInt(Integer.MIN_VALUE, Integer.MAX_VALUE) + "/" + r.nextLong(Long.MIN_VALUE, Long.MAX_VALUE));
        System.out.println(Double.doubleToLongBits(r.nextDouble()) + "/" + Double.doubleToLongBits(r.nextDouble(9.0))
            + "/" + Double.doubleToLongBits(r.nextDouble(-6.0, 2.0)));
    }
    public static void main(String[] args) {
        SplittableRandom parent = new SplittableRandom(42L);
        draw(parent);
        SplittableRandom child = parent.split();
        draw(child);
        draw(parent);
        draw(child.split());
        System.out.println(Arrays.toString(child.ints(5, -77, 77).toArray()));
        System.out.println(Arrays.toString(parent.longs(4, 0, 64).toArray()));
        System.out.println(Arrays.toString(parent.ints().limit(3).toArray()));
        System.out.println(Arrays.toString(child.longs().limit(2).toArray()));
        for (double d : parent.doubles(4, -3.0, 4.0).toArray()) {
            System.out.println(Double.doubleToLongBits(d));
        }
        SplittableRandom a = new SplittableRandom(Long.MIN_VALUE);
        SplittableRandom b = new SplittableRandom(Long.MIN_VALUE);
        try {
            a.nextInt(0);
        } catch (IllegalArgumentException expected) {
            System.out.println("bad bound");
        }
        try {
            a.nextLong(4, 4);
        } catch (IllegalArgumentException expected) {
            System.out.println("bad range");
        }
        System.out.println(a.nextLong() == b.nextLong());
        System.out.println(new SplittableRandom().nextInt(1));
    }
}

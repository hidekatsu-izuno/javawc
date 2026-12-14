import java.util.SplittableRandom;

public class SplittableBytesProbe {
    public static void main(String[] args) {
        SplittableRandom random = new SplittableRandom(-101);
        for (int n : new int[] {0, 1, 7, 8, 9, 23}) {
            byte[] bytes = new byte[n];
            random.nextBytes(bytes);
            for (byte b : bytes) System.out.println(b);
            System.out.println(random.nextLong());
        }
        try {
            random.nextBytes(null);
        } catch (NullPointerException expected) {
            System.out.println("null bytes");
        }
    }
}

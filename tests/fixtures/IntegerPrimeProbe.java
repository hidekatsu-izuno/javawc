import java.math.BigInteger;
import java.util.Random;

public class IntegerPrimeProbe {
    static class Source extends Random {
        int words, fills;
        Source(long seed) { super(seed); }
        public int nextInt() { words++; return super.nextInt(); }
        public void nextBytes(byte[] bytes) { fills++; super.nextBytes(bytes); }
    }

    static void generate(int bits, int mode) {
        Source random = new Source(0x123456789ABCDEFL + bits);
        try {
            BigInteger n;
            if (mode == -2) n = new BigInteger(bits, random);
            else if (mode == -1) n = BigInteger.probablePrime(bits, random);
            else n = new BigInteger(bits, mode, random);
            System.out.println(bits + " " + mode + " " + n.toString(16)
                    + " " + random.words + "/" + random.fills + " " + random.nextLong());
        } catch (IllegalArgumentException | ArithmeticException e) {
            System.out.println(e);
        }
    }

    public static void main(String[] args) {
        for (int bits : new int[]{-1, 0, 1, 2, 3, 4, 6, 7, 8, 17, 31, 32, 33, 63,
                64, 65, 91, 94, 95, 96, 99, 100, 127, 128, 191, 256, 512, 1024}) {
            for (int mode : new int[]{-2, -1, 0, 1, 12}) generate(bits, mode);
        }
        for (String text : new String[]{"-101", "-9", "-2", "-1", "0", "1", "2", "3", "4",
                "37", "561", "1105", "1729", "2147483647", "18446744073709551615",
                "170141183460469231731687303715884105727"}) {
            BigInteger n = new BigInteger(text);
            System.out.print(n + " " + n.isProbablePrime(100) + " " + n.isProbablePrime(0) + " ");
            try { System.out.println(n.nextProbablePrime()); }
            catch (ArithmeticException e) { System.out.println(e); }
        }
        System.out.println(new BigInteger(0, (Random) null));
        try { BigInteger.probablePrime(32, null); }
        catch (NullPointerException expected) { System.out.println("null"); }
        try {
            new BigInteger(96, 20, new Random() {
                public void nextBytes(byte[] input) { throw new IllegalStateException("random"); }
            });
        } catch (IllegalStateException e) { System.out.println(e); }
    }
}

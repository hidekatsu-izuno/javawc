import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.security.SecureRandom;
import java.util.Arrays;

public final class SecureRandomSeedProbe {
    private static void range(SecureRandom random, int length) {
        for (boolean staticMethod : new boolean[] { true, false }) {
            try {
                byte[] bytes = staticMethod ? SecureRandom.getSeed(length) : random.generateSeed(length);
                System.out.println(staticMethod + "|" + length + "|" + bytes.length);
            } catch (IllegalArgumentException | NegativeArraySizeException | OutOfMemoryError failure) {
                System.out.println(staticMethod + "|" + length + "|" + failure.getClass().getName()
                        + "|" + failure.getMessage());
            }
        }
    }

    public static void main(String[] args) throws Exception {
        Method method = SecureRandom.class.getDeclaredMethod("getSeed", int.class);
        System.out.println(Modifier.isPublic(method.getModifiers()) + "|"
                + Modifier.isStatic(method.getModifiers()) + "|" + (method.getReturnType() == byte[].class));
        SecureRandom random = new SecureRandom();
        for (int length : new int[] {
                Integer.MIN_VALUE, -1, 0, 1, 4096, Integer.MAX_VALUE - 1, Integer.MAX_VALUE
        }) {
            range(random, length);
        }
        byte[] first = SecureRandom.getSeed(64);
        byte[] second = SecureRandom.getSeed(64);
        System.out.println((SecureRandom.getSeed(0) != SecureRandom.getSeed(0)) + "|"
                + (first != second) + "|" + !Arrays.equals(first, second) + "|"
                + !Arrays.equals(first, new byte[first.length]));

        SecureRandom left = SecureRandom.getInstance("SHA1PRNG");
        SecureRandom right = SecureRandom.getInstance("SHA1PRNG");
        byte[] seed = new byte[] { 12, 34, 56, 78 };
        left.setSeed(seed);
        right.setSeed(seed);
        SecureRandom.getSeed(17);
        left.generateSeed(93);
        byte[] expected = new byte[24];
        byte[] actual = new byte[24];
        left.nextBytes(actual);
        right.nextBytes(expected);
        System.out.println(Arrays.equals(expected, actual));
    }
}

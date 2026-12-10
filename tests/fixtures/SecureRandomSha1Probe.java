import java.security.NoSuchAlgorithmException;
import java.security.SecureRandom;
import java.util.Arrays;

public final class SecureRandomSha1Probe {
    private static final class Fixed extends SecureRandom {
        @Override
        public void nextBytes(byte[] output) {
            for (int i = 0; i < output.length; i++) output[i] = (byte) (i + 1);
        }
    }

    private static String hex(byte[] bytes) {
        StringBuilder result = new StringBuilder();
        for (byte value : bytes) {
            result.append("0123456789abcdef".charAt((value >> 4) & 15));
            result.append("0123456789abcdef".charAt(value & 15));
        }
        return result.toString();
    }

    private static SecureRandom prng() throws NoSuchAlgorithmException {
        SecureRandom random = SecureRandom.getInstance("sha1prng");
        random.setSeed(new byte[] { 1, 2, 3, 4 });
        return random;
    }

    public static void main(String[] args) throws Exception {
        SecureRandom random = prng();
        System.out.println("algorithm=" + random.getAlgorithm() + "/" + new SecureRandom().getAlgorithm());
        byte[] sequence = new byte[73];
        random.nextBytes(sequence);
        System.out.println("bytes=" + hex(sequence));
        SecureRandom split = prng();
        byte[] prefix = new byte[3];
        byte[] suffix = new byte[70];
        split.nextBytes(prefix);
        split.nextBytes(suffix);
        System.out.println("split=" + hex(sequence).equals(hex(prefix) + hex(suffix)));
        split = prng();
        split.nextBytes(prefix);
        split.setSeed(new byte[] { 5, 6, 7 });
        byte[] refreshed = new byte[37];
        split.nextBytes(refreshed);
        System.out.println("reseed=" + hex(refreshed));

        random = SecureRandom.getInstance("SHA1PRNG");
        random.setSeed(0x8877665544332211L);
        random.setSeed(0L);
        System.out.println("numbers=" + random.nextLong() + "/" + random.nextInt()
            + "/" + random.nextInt(1024) + "/" + random.nextInt(1073741825));
        Fixed fixed = new Fixed();
        System.out.println("override=" + fixed.nextInt() + "/" + fixed.nextLong() + "/" + fixed.nextInt(7));
        random = prng();
        byte[] independent = random.generateSeed(29);
        System.out.println("entropy=" + independent.length + "/" + (random.nextLong() == prng().nextLong())
            + "/" + (new SecureRandom(new byte[] { 1 }).generateSeed(0).length == 0));
        try {
            SecureRandom.getInstance("missing-probe");
        } catch (NoSuchAlgorithmException expected) {
            System.out.println("unknown=" + expected.getMessage());
        }
        try {
            SecureRandom.getInstance(null);
        } catch (NullPointerException expected) {
            System.out.println("nullAlgorithm=" + expected.getMessage());
        }
        try {
            random.generateSeed(-1);
        } catch (RuntimeException expected) {
            System.out.println("seedSize=" + expected.getClass().getName() + "/" + expected.getMessage());
        }
        try {
            random.nextInt(0);
        } catch (IllegalArgumentException expected) {
            System.out.println("bound=" + expected.getMessage());
        }
        System.out.println("throws=" + Arrays.toString(
            SecureRandom.class.getMethod("getInstance", String.class).getExceptionTypes()));
    }
}

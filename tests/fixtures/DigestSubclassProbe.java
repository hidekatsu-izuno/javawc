import java.nio.ByteBuffer;
import java.security.DigestException;
import java.security.MessageDigest;
import java.security.MessageDigestSpi;
import java.util.Arrays;

public final class DigestSubclassProbe {
    private static final class Accumulator extends MessageDigest {
        private int sum;

        Accumulator() {
            super("Accumulator");
        }

        @Override protected void engineUpdate(byte value) {
            sum += value & 255;
        }

        @Override protected void engineUpdate(byte[] values, int offset, int length) {
            for (int i = 0; i < length; i++) {
                engineUpdate(values[offset + i]);
            }
        }

        @Override protected byte[] engineDigest() {
            byte[] value = {(byte) sum, (byte) (sum >>> 8)};
            engineReset();
            return value;
        }

        @Override protected int engineGetDigestLength() {
            return 2;
        }

        @Override protected void engineReset() {
            sum = 0;
        }
    }

    public static void main(String[] args) throws Exception {
        MessageDigest accumulator = new Accumulator();
        System.out.println(accumulator.getAlgorithm() + ":" + accumulator.getDigestLength() + ":"
                + (accumulator instanceof MessageDigestSpi));
        accumulator.update((byte) 250);
        accumulator.update(new byte[] {1, 2, 3, 4}, 1, 2);
        ByteBuffer heap = ByteBuffer.wrap(new byte[] {4, 5, 6, 7});
        heap.position(1);
        heap.limit(3);
        accumulator.update(heap.slice());
        ByteBuffer direct = ByteBuffer.allocateDirect(6);
        direct.put(new byte[] {8, 9, 10, 11});
        direct.flip();
        direct.position(1);
        accumulator.update(direct.asReadOnlyBuffer());
        System.out.println(Arrays.toString(accumulator.digest(new byte[] {12, 13})));
        accumulator.update((byte) 100);
        byte[] output = {-1, -1, -1, -1, -1};
        int written = accumulator.digest(output, 2, 2);
        System.out.println(written + ":" + Arrays.toString(output) + ":"
                + Arrays.toString(accumulator.digest()));
        accumulator.update((byte) 123);
        accumulator.reset();
        System.out.println(Arrays.toString(accumulator.digest()));
        try {
            accumulator.update(null, 0, 0);
        } catch (IllegalArgumentException error) {
            System.out.println(error.getMessage());
        }
        try {
            accumulator.digest(output, 1, 1);
        } catch (DigestException error) {
            System.out.println(error.getMessage());
        }
        System.out.println(MessageDigestSpi.class.getDeclaredMethod("engineDigest",
                byte[].class, int.class, int.class).getExceptionTypes()[0].getName());
        MessageDigest sha = MessageDigest.getInstance("SHA-256");
        sha.update(ByteBuffer.wrap(new byte[] {1, 2, 3}));
        System.out.println(sha.getDigestLength() + ":" + Arrays.toString(sha.digest(new byte[] {4, 5})));
    }
}

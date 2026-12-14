import java.nio.ByteBuffer;

public final class ByteBufferMismatchProbe {
    public static void main(String[] args) {
        ByteBuffer left = ByteBuffer.wrap(new byte[] {9, 1, -2, 3, 4, 5}, 1, 4);
        ByteBuffer right = ByteBuffer.allocateDirect(5);
        right.put(new byte[] {1, -2, 3, 4}).flip();
        System.out.println(left.mismatch(right));
        System.out.println(right.mismatch(left.asReadOnlyBuffer()));
        right.put(2, (byte) -3);
        System.out.println(left.mismatch(right.asReadOnlyBuffer()));
        System.out.println(right.mismatch(left.slice()));
        right.limit(2);
        System.out.println(right.mismatch(left));
        System.out.println(left.mismatch(right));
        System.out.println(left.mismatch(ByteBuffer.allocate(0)));
        System.out.println(left.position() + ":" + right.position());
        try { left.mismatch(null); }
        catch (NullPointerException expected) { System.out.println(expected); }
    }
}

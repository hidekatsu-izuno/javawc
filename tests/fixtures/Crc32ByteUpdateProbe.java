import java.util.zip.CRC32;

public final class Crc32ByteUpdateProbe {
    private static void compare(String name, CRC32 scalar, CRC32 bulk) {
        long actual = scalar.getValue();
        if (actual != bulk.getValue()) throw new AssertionError(name);
        System.out.println(name + " " + Long.toHexString(actual));
    }

    public static void main(String[] args) {
        CRC32 scalar = new CRC32();
        CRC32 bulk = new CRC32();
        byte[] input = new byte[256];
        for (int i = 0; i < input.length; i++) {
            input[i] = (byte) i;
            scalar.update(i | (i % 2 == 0 ? 0xffff0000 : 0x12340000));
        }
        bulk.update(input);
        compare("all low bytes", scalar, bulk);

        for (int size : new int[] {0, 1, 7, 8, 15, 16, 31, 255}) {
            scalar.reset();
            bulk.reset();
            scalar.update(input, 1, size);
            scalar.update(Integer.MIN_VALUE);
            scalar.update(Integer.MAX_VALUE);
            scalar.update(input, 1, size);
            bulk.update(input, 1, size);
            bulk.update(new byte[] {0, -1});
            bulk.update(input, 1, size);
            compare("mixed " + size, scalar, bulk);
        }

        scalar.reset();
        bulk.reset();
        for (int digit = '1'; digit <= '9'; digit++) scalar.update(digit);
        bulk.update(new byte[] {'1', '2', '3', '4', '5', '6', '7', '8', '9'});
        compare("standard vector", scalar, bulk);
    }
}

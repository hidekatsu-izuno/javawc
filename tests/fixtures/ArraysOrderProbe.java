import java.util.Arrays;
import java.util.Comparator;

public final class ArraysOrderProbe {
    private static void error(Runnable operation) {
        try {
            operation.run();
            throw new AssertionError("expected exception");
        } catch (IllegalArgumentException | ArrayIndexOutOfBoundsException failure) {
            System.out.println(failure.getClass().getSimpleName() + ":" + failure.getMessage());
        }
    }

    public static void main(String[] ignored) {
        byte[] bytes = {5, 127, -1, 0, -128, 7};
        Arrays.sort(bytes, 1, 5);
        System.out.println(Arrays.toString(bytes) + ":" + Arrays.binarySearch(bytes, 1, 5, (byte) -1));

        short[] shorts = {256, -1, 0, Short.MIN_VALUE, Short.MAX_VALUE};
        Arrays.sort(shorts);
        System.out.println(Arrays.toString(shorts) + ":" + Arrays.binarySearch(shorts, (short) 9));

        char[] chars = {'\ufffe', '\u0000', '\uffff', 'a', '\u8000'};
        Arrays.sort(chars);
        System.out.println((int) chars[0] + ":" + (int) chars[2] + ":" + (int) chars[4]
                + ":" + Arrays.binarySearch(chars, 1, 4, '\u8001'));

        int[] ints = {Integer.MAX_VALUE, 5, -1, Integer.MIN_VALUE, -1, 10};
        Arrays.sort(ints);
        System.out.println(Arrays.toString(ints) + ":" + Arrays.binarySearch(ints, -1)
                + ":" + Arrays.binarySearch(ints, 1, 3, 0));

        long[] longs = {17, Long.MAX_VALUE, 0, Long.MIN_VALUE, 19};
        Arrays.sort(longs, 1, 4);
        System.out.println(Arrays.toString(longs) + ":" + Arrays.binarySearch(longs, 1, 4, Long.MIN_VALUE)
                + ":" + Arrays.binarySearch(new long[0], 1L));

        float[] floats = {Float.intBitsToFloat(0xffc01234), 0.0f, 5.0f, -0.0f, Float.NEGATIVE_INFINITY};
        Arrays.sort(floats);
        System.out.println(Arrays.toString(floats) + ":" + Arrays.binarySearch(floats, -0.0f)
                + ":" + Arrays.binarySearch(floats, 0.0f) + ":" + Arrays.binarySearch(floats, Float.NaN)
                + ":" + Integer.toHexString(Float.floatToRawIntBits(floats[4])));

        double[] doubles = {7, Double.NaN, -0.0, Double.POSITIVE_INFINITY, 0.0, 4, -1};
        Arrays.sort(doubles, 1, 6);
        System.out.println(Arrays.toString(doubles) + ":" + Arrays.binarySearch(doubles, 1, 6, 3.0));

        String[] ascending = {"a", "bb", "cc", "ddd", "ffff"};
        System.out.println(Arrays.binarySearch(ascending, "cc") + ":"
                + Arrays.binarySearch(ascending, 1, 4, "aba", null));

        StringBuilder calls = new StringBuilder();
        Comparator<String> byLength = (a, b) -> {
            calls.append(a).append('/').append(b).append(';');
            return Integer.compare(a.length(), b.length());
        };
        System.out.println(Arrays.binarySearch(ascending, ".....", byLength)
                + ":" + Arrays.binarySearch(ascending, 1, 4, ".", byLength) + ":" + calls);

        try {
            Arrays.binarySearch(new Object[] {new Object()}, new Object());
            throw new AssertionError("expected ClassCastException");
        } catch (ClassCastException expected) {
            System.out.println("incomparable");
        }
        error(() -> Arrays.sort(ints, 3, 1));
        error(() -> Arrays.sort(ints, -1, 2));
        error(() -> Arrays.binarySearch(longs, 1, 7, 0));
        System.out.println(Arrays.binarySearch(ints, ints.length, ints.length, 1));
    }
}

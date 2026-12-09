import java.lang.reflect.Array;
import java.util.Arrays;
import java.util.Objects;

public class ArraysContentProbe {
    static class Key {
        static int comparisons;
        final int number;
        Key(int number) { this.number = number; }
        public boolean equals(Object other) {
            comparisons++;
            return other instanceof Key && ((Key)other).number == number;
        }
        public int hashCode() { return number * 3; }
    }

    public static void main(String[] args) {
        check(Arrays.equals((Object[]) null, (Object[]) null));
        check(!Arrays.equals((Object[]) null, new Object[0]));
        check(Arrays.equals(new boolean[] { true }, new boolean[] { true }));
        check(!Arrays.equals(new byte[] { -1 }, new byte[] { -2 }));
        check(Arrays.equals(new char[] { '\uffff' }, new char[] { '\uffff' }));
        check(Arrays.equals(new short[] { -1 }, new short[] { -1 }));
        check(!Arrays.equals(new int[] { 2 }, new int[] { 2, 2 }));
        check(Arrays.equals(new long[] { Long.MIN_VALUE }, new long[] { Long.MIN_VALUE }));
        float nan = Float.intBitsToFloat(0xffd01234);
        double nan64 = Double.longBitsToDouble(0xfff800000000abcdL);
        check(Arrays.equals(new float[] { nan }, new float[] { Float.NaN }));
        check(Arrays.equals(new double[] { nan64 }, new double[] { Double.NaN }));
        check(!Arrays.equals(new float[] { -0.0f }, new float[] { 0.0f }));
        check(!Arrays.equals(new double[] { -0.0 }, new double[] { 0.0 }));
        check(Arrays.hashCode((Object[]) null) == 0 && Arrays.hashCode(new int[0]) == 1);
        System.out.println(Arrays.hashCode(new boolean[] { true, false }));
        System.out.println(Arrays.hashCode(new byte[] { -123, 5 }));
        System.out.println(Arrays.hashCode(new char[] { '\uffff', 'A' }));
        System.out.println(Arrays.hashCode(new short[] { -32768, 3 }));
        System.out.println(Arrays.hashCode(new int[] { Integer.MAX_VALUE, -3 }));
        System.out.println(Arrays.hashCode(new long[] { Long.MIN_VALUE, Long.MAX_VALUE }));
        check(Arrays.hashCode(new float[] { nan }) == Arrays.hashCode(new float[] { Float.NaN }));
        check(Arrays.hashCode(new double[] { nan64 }) == Arrays.hashCode(new double[] { Double.NaN }));
        System.out.println(Arrays.hashCode(new float[] { nan, -0.0f }));
        System.out.println(Arrays.hashCode(new double[] { nan64, -0.0 }));
        Key first = new Key(9);
        check(Arrays.equals(new Object[] { first, null }, new Object[] { new Key(9), null }));
        check(Key.comparisons == 1);
        check(Arrays.equals(new Object[] { first }, new Object[] { first }));
        boolean legacy = System.getProperty("java.specification.version").equals("1.8");
        check(Key.comparisons == (legacy ? 2 : 1));
        Object[] nested = {new int[] { 2, 3 }, new Object[] { first, null }, new double[] { nan64 }};
        Object[] matching = {new int[] { 2, 3 }, new Object[] { new Key(9), null }, new double[] { Double.NaN }};
        check(!Arrays.equals(nested, matching));
        check(Arrays.deepEquals(nested, matching));
        check(Objects.deepEquals(nested, matching));
        check(!Objects.deepEquals(new long[] { 2 }, new int[] { 2 }));
        check(Arrays.deepHashCode(nested) == Arrays.deepHashCode(matching));
        System.out.println(Arrays.deepHashCode(nested));
        System.out.println(Objects.hash(first, null, "value"));
        Object[] loop = new Object[1];
        loop[0] = loop;
        check(Arrays.hashCode(loop) == 31 + System.identityHashCode(loop));

        Object[] array = (Object[]) Array.newInstance(Key.class, 1, 1, 1);
        Object[] equivalent = (Object[]) Array.newInstance(Key.class, 1, 1, 1);
        check(array != equivalent && Objects.deepEquals(array, equivalent));
        check(Arrays.deepHashCode(array) == Arrays.deepHashCode(equivalent));
        checkFilling();
        System.out.println("array content");
    }

    private static void checkFilling() {
        boolean[] flags = new boolean[2];
        Arrays.fill(flags, true);
        Arrays.fill(flags, 1, 2, false);
        check(flags[0] && !flags[1]);
        byte[] bytes = new byte[2];
        Arrays.fill(bytes, (byte) -5);
        Arrays.fill(bytes, 0, 1, (byte) -3);
        check(bytes[0] == -3 && bytes[1] == -5);
        char[] chars = new char[2];
        Arrays.fill(chars, '\uffff');
        Arrays.fill(chars, 1, 2, '!');
        check(chars[0] == '\uffff' && chars[1] == '!');
        short[] shorts = new short[2];
        Arrays.fill(shorts, (short) -1);
        Arrays.fill(shorts, 0, 1, Short.MIN_VALUE);
        check(shorts[0] == Short.MIN_VALUE && shorts[1] == -1);
        int[] ints = new int[2];
        Arrays.fill(ints, Integer.MIN_VALUE);
        Arrays.fill(ints, 1, 2, 0);
        check(ints[0] == Integer.MIN_VALUE && ints[1] == 0);
        long[] longs = new long[2];
        Arrays.fill(longs, Long.MIN_VALUE);
        Arrays.fill(longs, 1, 2, 0L);
        check(longs[0] == Long.MIN_VALUE && longs[1] == 0L);
        float[] floats = new float[2];
        Arrays.fill(floats, -0.0f);
        Arrays.fill(floats, 1, 2, Float.POSITIVE_INFINITY);
        check(Float.floatToRawIntBits(floats[0]) == Integer.MIN_VALUE && Float.isInfinite(floats[1]));
        double[] doubles = new double[2];
        Arrays.fill(doubles, Double.NaN);
        Arrays.fill(doubles, 0, 1, -0.0);
        check(Double.doubleToRawLongBits(doubles[0]) == Long.MIN_VALUE && Double.isNaN(doubles[1]));
        Object[] strings = new String[2];
        Arrays.fill(strings, "value");
        Arrays.fill(strings, 1, 2, null);
        Arrays.fill(strings, 0, 0, new Object());
        try { Arrays.fill(strings, 0, 2, new Object()); throw new AssertionError(); }
        catch (ArrayStoreException expected) {}
        check(strings[0].equals("value") && strings[1] == null);
        try { Arrays.fill(strings, 1, 0, new Object()); throw new AssertionError(); }
        catch (IllegalArgumentException expected) {
            check(expected.getMessage().equals("fromIndex(1) > toIndex(0)"));
        }
    }

    private static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }
}

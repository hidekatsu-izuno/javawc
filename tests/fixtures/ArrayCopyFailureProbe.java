import java.io.PushbackReader;
import java.io.StringReader;

public class ArrayCopyFailureProbe {
    static void copy(Object src, int from, Object dst, int to, int length) {
        try {
            System.arraycopy(src, from, dst, to, length);
            System.out.println("copied");
        } catch (RuntimeException error) {
            System.out.println(error);
        }
    }
    public static void main(String[] args) throws Exception {
        char[] c = new char[3];
        Object[] objects = {"prefix", new Object()};
        String[] strings = new String[2];
        copy(c, -1, c, -2, -3);
        copy(c, 4, c, -2, -3);
        copy(c, 4, c, 5, -3);
        copy(c, 4, c, 5, 0);
        copy(c, 2, c, 1, 2);
        copy(c, 0, c, 2, 2);
        copy(c, Integer.MAX_VALUE, c, 0, Integer.MAX_VALUE);
        copy(new int[0], 0, new int[0], 0, 1);
        copy(objects, 1, strings, 0, 2);
        copy(objects, 0, strings, 1, 2);
        copy(new int[1][], 0, objects, 2, 2);
        copy(new String[1][], 0, objects, 2, 2);
        copy(new String[1][], 0, strings, 0, 2);
        copy(new int[1][], 0, objects, 0, 2);
        copy(new int[1], -1, c, 0, 1);
        copy(c, 0, objects, 0, 0);
        copy(objects, 0, c, 0, 0);
        copy("bad", 0, c, 0, 0);
        copy(c, 0, "bad", 0, 0);
        copy(null, 0, "bad", 0, 0);
        copy(objects, 0, strings, 0, 2);
        System.out.println(strings[0]);
        copy(new Integer[]{3}, 0, strings, 0, 1);
        copy(new String[]{"text"}, 0, new Runnable[2], 0, 1);
        copy(new String[][]{{"a"}}, 0, strings, 0, 1);
        copy(new int[][]{{1}}, 0, strings, 0, 1);
        copy(objects, 0, new String[1][], 0, 1);
        copy(new String[0], 0, new Integer[0], 0, 0);
        copy(new Object(), -1, null, 0, 0);
        copy("x", 0, new Object(), 0, 0);
        for (Object array : new Object[]{new boolean[1], new byte[1], new short[1],
                new int[1], new long[1], new float[1], new double[1], c, strings}) {
            copy(array, Integer.MIN_VALUE, array, 0, 0);
            copy(array, 0, array, Integer.MAX_VALUE, 1);
        }
        copy(new byte[1], 0, new boolean[1], 0, 1);
        copy(new char[1], 0, new short[1], 0, 1);
        copy(new Object[]{null, "x"}, 0, strings, 0, 2);
        System.out.println(strings[0] + ":" + strings[1]);
        int[] overlap = {1, 2, 3, 4};
        copy(overlap, 0, overlap, 1, 3);
        System.out.println(java.util.Arrays.toString(overlap));
        copy(overlap, 1, overlap, 0, 3);
        System.out.println(java.util.Arrays.toString(overlap));
        PushbackReader reader = new PushbackReader(new StringReader("a"), 4);
        try { reader.unread(c, 2, 2); }
        catch (IndexOutOfBoundsException error) { System.out.println(error); }
        System.out.println(reader.read());
    }
}

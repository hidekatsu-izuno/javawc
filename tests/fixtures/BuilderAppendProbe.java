import java.util.Arrays;

public class BuilderAppendProbe {
    public static void main(String[] args) {
        for (int codePoint : new int[]{-1, Integer.MIN_VALUE, 0, 65, 255, 256, 0xd800, 0xdfff,
                0xffff, 0x10000, 0x1f600, 0x10ffff, 0x110000, 0x123abcd, Integer.MAX_VALUE}) {
            StringBuilder builder = new StringBuilder(0);
            StringBuffer buffer = new StringBuffer(0);
            check("builder " + codePoint, builder, builder::capacity, () -> builder.appendCodePoint(codePoint));
            check("buffer " + codePoint, buffer, buffer::capacity, () -> buffer.appendCodePoint(codePoint));
        }

        char[] units = {'a', '\u0100', '\ud83d', '\ude00', 'b'};
        for (int[] range : new int[][]{{0, 0}, {5, 0}, {0, -1}, {0, 7}, {-1, 1}, {6, 0}, {-1, 0},
                {1, 3}, {0, 5}, {Integer.MAX_VALUE, 1}, {4, Integer.MAX_VALUE}, {0, 0, 1},
                {-1, -1, 1}, {0, -1, 1}, {0, 7, 1}}) {
            char[] source = range.length == 2 ? units : null;
            StringBuilder builder = new StringBuilder(1).append('p');
            StringBuffer buffer = new StringBuffer(1).append('p');
            check("builder " + Arrays.toString(range), builder, builder::capacity,
                () -> builder.append(source, range[0], range[1]));
            check("buffer " + Arrays.toString(range), buffer, buffer::capacity,
                () -> buffer.append(source, range[0], range[1]));
        }

        StringBuilder builder = new StringBuilder(1).append(units, 0, 1);
        WidthProbe first = new WidthProbe();
        builder.append(first);
        System.out.println("slice followed by wide char " + first.reads + "/" + rendered(builder));
        StringBuffer buffer = new StringBuffer(1).appendCodePoint(0x1f600);
        WidthProbe second = new WidthProbe();
        buffer.append(second);
        System.out.println("code point followed by wide char " + second.reads + "/" + rendered(buffer));

        StringBuilder copy = new StringBuilder().append(units, 1, 3);
        units[1] = 'X';
        System.out.println("copied slice " + rendered(copy));
    }

    private interface Capacity { int get(); }

    private interface Append { CharSequence run(); }

    private static void check(String label, CharSequence target, Capacity capacity, Append append) {
        try {
            boolean same = append.run() == target;
            System.out.println(label + "/" + capacity.get() + "/" + same + "/" + rendered(target));
        } catch (IllegalArgumentException | IndexOutOfBoundsException | NullPointerException | OutOfMemoryError error) {
            System.out.println(label + "/" + capacity.get() + "/" + rendered(target) + "/"
                + error.getClass().getSimpleName() + "/" + error.getMessage());
        }
    }

    private static String rendered(CharSequence value) {
        int[] units = new int[value.length()];
        for (int index = 0; index < units.length; index++) units[index] = value.charAt(index);
        return Arrays.toString(units);
    }

    private static final class WidthProbe implements CharSequence {
        int reads;

        @Override public int length() { return 1; }

        @Override public char charAt(int index) { reads++; return '\u0100'; }

        @Override public CharSequence subSequence(int start, int end) { throw new AssertionError(); }
    }
}

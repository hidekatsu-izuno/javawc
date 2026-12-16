import java.util.Arrays;
import java.util.stream.IntStream;

public final class IntStreamUnicodeProbe {
    private static final class Mutable implements CharSequence {
        String value = "";
        public int length() { return value.length(); }
        public char charAt(int index) { return value.charAt(index); }
        public CharSequence subSequence(int from, int to) { return value.substring(from, to); }
        public String toString() { throw new AssertionError("unexpected materialization"); }
    }

    public static void main(String[] args) {
        String text = "x\ud83d\ude00\ud800y\udc00\ud83d\ude01";
        Mutable mutable = new Mutable();
        CharSequence sequence = mutable;
        IntStream units = sequence.chars(), points = sequence.codePoints(), size = sequence.chars();
        mutable.value = text;
        System.out.println(Arrays.toString(units.toArray()));
        System.out.println(Arrays.toString(points.toArray()));
        System.out.println(size.count());
        text.codePoints().forEach(value -> System.out.println(Integer.toHexString(value)));
        System.out.println(Arrays.toString(text.chars().toArray()));
        System.out.println(Arrays.toString(text.codePoints().toArray()));
        System.out.println(text.chars().count() + ":" + text.codePoints().count() + ":"
                + text.codePoints().skip(1).limit(3).sum());
        for (int position : new int[] {1, 2, 3, 4, 5, 6, 7, 8, -1, 0, 9, Integer.MIN_VALUE}) {
            try {
                System.out.println(position + "=" + Integer.toHexString(text.codePointBefore(position)));
            } catch (StringIndexOutOfBoundsException error) {
                System.out.println(position + "=" + error.getMessage());
            }
        }
        System.out.println(Arrays.toString(IntStream.of(3, -1, Integer.MIN_VALUE, 2, 3)
                .sorted().distinct().toArray()));
        System.out.println(IntStream.rangeClosed(Integer.MAX_VALUE - 1, Integer.MAX_VALUE).sum()
                + ":" + IntStream.range(5, 2).count() + ":"
                + IntStream.range(-10, 10).count());
        System.out.println(IntStream.empty().sum() + ":" + IntStream.of(19).sum() + ":"
                + Arrays.stream(new int[] {3, 7, -1}).sum());
        IntStream stream = text.codePoints();
        System.out.println(stream.isParallel() + ":" + stream.parallel().isParallel()
                + ":" + stream.sequential().isParallel());
        stream.onClose(() -> System.out.println("closed once"));
        System.out.println(stream.count());
        try {
            stream.count();
        } catch (IllegalStateException error) {
            System.out.println(error.getMessage());
        }
        stream.close();
        stream.close();
    }
}

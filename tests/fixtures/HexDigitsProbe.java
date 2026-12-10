import java.util.HexFormat;

public final class HexDigitsProbe {
    private static final class Sequence implements CharSequence {
        final String text;
        final StringBuilder visits = new StringBuilder();
        int lengths;

        Sequence(String text) { this.text = text; }
        public int length() { lengths++; return text.length(); }
        public char charAt(int index) { visits.append(index); return text.charAt(index); }
        public CharSequence subSequence(int from, int to) { throw new AssertionError("subSequence"); }
        public String toString() { throw new AssertionError("toString"); }
    }

    private static void report(Runnable action) {
        try { action.run(); }
        catch (RuntimeException e) {
            System.out.println(e.getClass().getSimpleName() + ":" + e.getMessage());
        }
    }

    public static void main(String[] args) {
        for (int value : new int[]{'0', '9', 'A', 'F', 'a', 'f', '/', 'g', 'Ｆ', '١', 0x10030}) {
            System.out.print(HexFormat.isHexDigit(value) + ":");
            report(() -> System.out.println(HexFormat.fromHexDigit(value)));
        }
        System.out.println("int:" + HexFormat.fromHexDigits("FFFFFFFF") + ":" +
            HexFormat.fromHexDigits("80000000") + ":" + HexFormat.fromHexDigits(""));
        System.out.println("long:" + HexFormat.fromHexDigitsToLong("ffffffffffffffff") + ":" +
            HexFormat.fromHexDigitsToLong("8000000000000000") + ":" + HexFormat.fromHexDigitsToLong(""));
        Sequence slice = new Sequence("xAb03Y");
        System.out.println("slice:" + HexFormat.fromHexDigits(slice, 1, 5) + ":" + slice.lengths + ":" + slice.visits);
        Sequence whole = new Sequence("03f");
        System.out.println("whole:" + HexFormat.fromHexDigitsToLong(whole) + ":" + whole.lengths + ":" + whole.visits);
        Sequence zero = new Sequence("anything");
        System.out.println("empty range:" + HexFormat.fromHexDigitsToLong(zero, 4, 4) + ":" + zero.lengths + ":" + zero.visits);

        report(() -> HexFormat.fromHexDigits("abcd", -1, 1));
        report(() -> HexFormat.fromHexDigitsToLong("abcd", 2, 1));
        report(() -> HexFormat.fromHexDigits("abcd", 2, 5));
        report(() -> HexFormat.fromHexDigits(null, 0, 1));
        report(() -> HexFormat.fromHexDigits("x00000000"));
        report(() -> HexFormat.fromHexDigitsToLong("x0000000000000000"));
        report(() -> HexFormat.fromHexDigits("+1"));
        report(() -> HexFormat.fromHexDigitsToLong("-1"));
    }
}

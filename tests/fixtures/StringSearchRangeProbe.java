public final class StringSearchRangeProbe {
    public static void main(String[] args) {
        String text = "a\ud83d\ude00b\ud83d\ude00ababa";
        for (int end : new int[] {2, 3, 5, 6, text.length()}) {
            System.out.println(text.indexOf(0x1f600, 2, end) + " " + text.indexOf("aba", 2, end));
            System.out.println(text.indexOf("", end, end) + " " + text.indexOf("b", end, end));
        }
        for (int[] range : new int[][] {{-1, 3}, {5, 3}, {0, 20}}) {
            try {
                text.indexOf(0x110000, range[0], range[1]);
                throw new AssertionError("Expected range error");
            } catch (IndexOutOfBoundsException expected) {
                System.out.println(expected.getClass().getName() + " " + expected.getMessage());
            }
        }
        try {
            text.indexOf(null, -1, 3);
            throw new AssertionError("Expected NullPointerException");
        } catch (NullPointerException expected) {
            System.out.println("null needle");
        }
    }
}

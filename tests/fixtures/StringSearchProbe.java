public final class StringSearchProbe {
    public static void main(String[] args) {
        String text = "a\ud83d\ude00b\ud83d\ude00ababa";
        for (int from : new int[] {-2, 0, 1, 2, 3, 4, 9, 20, Integer.MAX_VALUE}) {
            System.out.println(text.indexOf(0x1f600, from) + " " + text.lastIndexOf(0x1f600, from));
            System.out.println(text.indexOf("aba", from) + " " + text.lastIndexOf("aba", from));
            System.out.println(text.indexOf("", from) + " " + text.lastIndexOf("", from));
        }
        System.out.println(text.indexOf(0xde00) + " " + text.lastIndexOf(0xd83d));
        System.out.println(text.indexOf(-1) + " " + text.lastIndexOf(0x110000));
        System.out.println(text.indexOf("\ud83d\ude00a") + " " + text.lastIndexOf("aba"));
        System.out.println("".indexOf("a") + " " + "".lastIndexOf(0x1f600));
        try {
            text.indexOf(null);
            throw new AssertionError("Expected NullPointerException");
        } catch (NullPointerException expected) {
            System.out.println("null needle");
        }
    }
}

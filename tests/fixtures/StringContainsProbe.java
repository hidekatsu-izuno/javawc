public final class StringContainsProbe {
    private static final class Display implements CharSequence {
        int calls;

        @Override public String toString() {
            calls++;
            return "\ud83d\udcbb";
        }
        @Override public int length() { throw new AssertionError(); }
        @Override public char charAt(int index) { throw new AssertionError(); }
        @Override public CharSequence subSequence(int begin, int end) { throw new AssertionError(); }
    }

    public static void main(String[] args) {
        String text = "a\ud83d\udcbbb\ud800";
        Display display = new Display();
        System.out.println(text.contains(display) + " " + display.calls + " "
            + text.contains(new StringBuilder("b")) + " " + text.contains("\ud800") + " "
            + text.contains("\udcbb") + " " + text.contains("") + " " + text.contains("missing"));
        try {
            text.contains(null);
        } catch (NullPointerException expected) {
            System.out.println("null rejected");
        }
    }
}

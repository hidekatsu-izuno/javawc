public class StringLinesProbe {
    public static void main(String[] args) {
        for (String text : new String[]{"", "\r", "\n\r", "a\r\nb\rc\n", "\n\nfoo\r\r\n",
                "\ud800\u2028\u0085\u2029x", "a\nb\nc"}) {
            System.out.println(text.lines().count());
            text.lines().forEach(line -> System.out.println(line.hashCode()));
        }
    }
}

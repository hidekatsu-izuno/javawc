public class StringStripProbe {
    static void describe(String input, String result) {
        System.out.println(result.length() + " " + result.hashCode() + " "
                + (input == result) + " " + (result == ""));
    }

    public static void main(String[] args) {
        for (String text : new String[]{"", " \t\n", "   x", "x   ", "x\ty",
                "\u2003\u3000hello\u2028", "\u00a0x\u00a0", "\u2007x\u202f",
                "\0x\0", "\u001c\u001f", " \ud83d\ude00 ", "\ud800\u3000"}) {
            String input = new String(text);
            describe(input, input.strip());
            describe(input, input.stripLeading());
            describe(input, input.stripTrailing());
            describe(input, input.trim());
            System.out.println(input.isBlank());
        }
    }
}

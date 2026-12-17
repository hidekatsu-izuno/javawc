public class StringTextProbe {
    static void show(String value) {
        System.out.println(value.length() + " " + value.hashCode());
    }

    public static void main(String[] args) {
        for (String text : new String[]{"", " ", "  a\t\r\n  b  ", "   a\n  ", "\r\n\n\r", "a\rb\n",
                "\u2003\t\ud800\n\u001c  b\u2028", "\u00a0x\r\u3000  y\r", "  \n  a\n    b"}) {
            for (int n : new int[]{Integer.MIN_VALUE, -2, -1, 0, 3}) {
                show(text.indent(n));
            }
            show(text.stripIndent());
        }
        for (String text : new String[]{"", "x\ud800", "\\b\\t\\n\\r\\f\\s\\\"\\'\\\\",
                "\\0\\123\\377\\400\\77x", "a\\\r\nb\\\rc\\\nd", "\\8", "\\u1234", "x\\",
                "\\t\\9", "\\Ω", "\\\ud800", "\\😀", "\\0\\z"}) {
            try {
                show(text.translateEscapes());
            } catch (IllegalArgumentException expected) {
                show(expected.getMessage());
            }
        }
        String s = new String("test");
        System.out.println(s.describeConstable().get() == s);
        System.out.println(s.resolveConstantDesc(null) == s);
        int size = s.transform(String::length);
        System.out.println(size);
        try {
            s.transform(null);
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}

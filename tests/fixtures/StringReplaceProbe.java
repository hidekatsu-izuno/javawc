public class StringReplaceProbe {
    static class FixedHash {
        int calls;
        public int hashCode() { calls++; return -31; }
    }

    static class Text implements CharSequence {
        static String order = "";
        final String content;
        Text(String content) { this.content = content; }
        public int length() { return content.length(); }
        public char charAt(int index) { return content.charAt(index); }
        public CharSequence subSequence(int start, int end) { return content.substring(start, end); }
        public String toString() { order += content; return content; }
    }

    public static void main(String[] args) {
        String original = new String("pay/load.txt");
        System.out.println(original.replace('/', '.'));
        System.out.println(original.replace('/', '/') == original);
        System.out.println(original.replace('?', '!') == original);
        System.out.println("万🦀λ".replace('\ud83e', 'X').charAt(1) == 'X');
        System.out.println("aaabaaaab".replace("aaab", "expanded"));
        System.out.println("aaaa".replace("aa", "").length());
        System.out.println("aaaa".replace("a", "1234567890123456"));
        System.out.println("xx🦀xx".replace("x\ud83e", "q").length());
        System.out.println("xx🦀xx".replace("\udd80x", "q").length());
        System.out.println("abcabcab".replace("abcab", "X"));
        System.out.println("aaaaaa".replace("aaa", "aa"));
        System.out.println("abababa".replace("aba", "!"));
        System.out.println("a.b[.*].b".replace(".b", "$\\"));
        System.out.println("line\u0000break".replace("\u0000", "!"));
        System.out.println("123".replace("", "|"));
        System.out.println("🦀".replace("", "-").length());
        System.out.println("🦀".replace("\ud83e", "X").charAt(0) == 'X');
        System.out.println("🦀".replace("\udd80", "X").charAt(1) == 'X');
        System.out.println(original.replace("??", "") == original);
        System.out.println("abcd".replace(new Text("ab"), new Text("xy")));
        System.out.println(Text.order);
        try {
            original.replace(new Text("pay"), (CharSequence) null);
        } catch (NullPointerException ex) {
            System.out.println(Text.order);
        }

        for (int n : new int[] {65536, 65537}) {
            char[] data = new char[n];
            java.util.Arrays.fill(data, 'a');
            String run = new String(data);
            System.out.println(run.replace("aaaa", "abcdef").hashCode());
            System.out.println(run.replace("aa", "").length());
            System.out.println(run.replace("abc", "xyz") == run);
        }

        FixedHash value = new FixedHash();
        System.out.println(value);
        System.out.println(value.calls);
        Object instance = new Object();
        System.out.println(instance.toString().equals("java.lang.Object@" + Integer.toHexString(instance.hashCode())));
        System.out.println(Integer.toHexString(0));
        System.out.println(Integer.toHexString(Integer.MIN_VALUE));
        System.out.println(Long.toHexString(-1));
        System.out.println(Long.toHexString(0x12ab13cd14ef15L));
    }
}

public class BuilderJoinProbe {
    static String pair(String a, String b) {
        return new StringBuilder().append(a).append(b).toString();
    }
    static String prefix(String x) {
        return new StringBuilder().append("前").append(x).toString();
    }
    static String suffix(String x) {
        return new StringBuilder().append(x).append((String)null).toString();
    }
    static String keep(String a, String b) {
        StringBuilder escaped = new StringBuilder();
        String text = escaped.append(a).append(b).toString();
        return escaped.append(text).toString();
    }
    static int calls;
    static String next(String x) {
        calls++;
        if (x == null) throw new IllegalArgumentException();
        return x;
    }
    static String effects(String a, String b) {
        return new StringBuilder().append(next(a)).append(next(b)).toString();
    }
    public static void main(String[] args) {
        String[] values = {null, "", "abc", "前", "\u0000", "\ud800", "\udc00"};
        long hash = 0;
        for (String a : values) {
            for (String b : values) {
                String s = pair(a, b);
                hash = hash * 31 + s.hashCode();
                hash = hash * 31 + s.length();
                hash = hash * 31 + prefix(a).hashCode();
                hash = hash * 31 + suffix(b).hashCode();
                hash = hash * 31 + keep(a, b).hashCode();
                try { hash = hash * 31 + effects(a, b).hashCode(); }
                catch (IllegalArgumentException expected) { hash++; }
            }
        }
        System.out.println(hash);
        System.out.println(calls);
        System.out.println(pair("a", "b") == pair("a", "b"));
        System.out.println(pair("a", "") == "a");
        System.out.println(pair("a", "b").intern() == "ab");
    }
}

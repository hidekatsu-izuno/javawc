public class LiteralHashProbe {
    static int calls;
    static boolean choose(boolean flag) { calls++; return flag; }

    static int select(boolean flag) {
        String s = choose(flag) ? "a-long-literal-with-32-characters\0😀" : "b-long-literal-with-32-characters\ud800";
        return s.hashCode();
    }

    static int nullable(boolean flag) {
        return (flag ? "present" : null).hashCode();
    }

    public static void main(String[] args) {
        System.out.println("".hashCode());
        System.out.println("Aa".hashCode());
        System.out.println("BB".hashCode());
        System.out.println("漢字\ud800\0😀".hashCode());
        String a = "x\udc00y";
        System.out.println(a.hashCode());
        System.out.println(select(true));
        System.out.println(select(false));
        System.out.println(calls);
        System.out.println(nullable(true));
        try {
            nullable(false);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println(expected.getClass().getName());
        }
    }
}

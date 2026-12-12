import java.util.Objects;

public final class IdentityTextProbe {
    static final class Custom {
        int calls;
        public int hashCode() { calls++; return -42; }
    }

    static final class Hostile {
        public int hashCode() { throw new AssertionError("hashCode"); }
        public String toString() { throw new AssertionError("toString"); }
        public boolean equals(Object obj) { throw new AssertionError("equals"); }
    }

    static void check(Object obj, boolean inherited) {
        String expected = obj.getClass().getName() + "@" + Integer.toHexString(System.identityHashCode(obj));
        if (!expected.equals(Objects.toIdentityString(obj))) throw new AssertionError("identity");
        if (inherited && !expected.equals(obj.toString())) throw new AssertionError("default");
        System.out.println(obj.getClass().getName());
    }

    public static void main(String[] args) {
        Custom custom = new Custom();
        check(custom, false);
        System.out.println(custom.calls);
        System.out.println(custom.toString());
        System.out.println(custom.calls);
        check(new Hostile(), false);
        check(new Object(), true);
        check("text", false);
        check(new int[0], true);
        check(new String[2][], true);
        check(new Custom[3], true);
        try {
            Objects.toIdentityString(null);
            throw new AssertionError("null");
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}

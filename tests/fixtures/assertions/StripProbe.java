public class StripProbe {
    static int effects;

    static class Parent {
        static { Child.check(); }
    }

    static final class Child extends Parent {
        static void check() { assert ++effects > 0; }
    }

    interface Contract {
        static void check() { assert ++effects > 0; }
    }

    static final class User {
        static final boolean $assertionsDisabled = Boolean.getBoolean("probe.disabled");
        static void check() {
            if (!$assertionsDisabled) throw new AssertionError("manual");
        }
    }

    static boolean condition() { effects++; return false; }
    static String detail() { effects++; return "detail"; }

    static void repeated(int value) {
        for (int i = 0; i < value; i++) {
            assert i == 0 || condition() : detail();
            effects += 10;
        }
    }

    public static void main(String[] args) {
        Child.check();
        Contract.check();
        System.out.println(effects);
        try {
            repeated(2);
        } catch (AssertionError e) {
            System.out.println(e.getMessage());
        } finally {
            System.out.println(effects);
        }
        try { User.check(); }
        catch (AssertionError e) { System.out.println(e.getMessage()); }
    }
}

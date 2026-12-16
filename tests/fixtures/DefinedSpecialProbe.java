import java.io.InputStream;
import java.lang.invoke.*;

public class DefinedSpecialProbe {
    public interface Contract {
        default int score(int x) { return x + 10; }
    }
    public abstract static class Ancestor {
        public abstract int implemented(int x);
        public int inherited(int x) { return x + 90; }
        public int value(int x) { return x + 100; }
    }
    public static class Parent extends Ancestor {
        public int implemented(int x) { return x + 120; }
        public int value(int x) { return x + 20; }
    }
    public abstract static class Intermediate extends Parent {
        public abstract int deferred(int x);
    }
    public static class Body extends Intermediate implements Contract {
        public int deferred(int x) { return x + 130; }
        public static Object create() { return new Body(); }
        private int secret(int x) { return x + 30; }
        public int value(int x) { return x + 40; }
        protected int offset(int x) { return x + 70; }
        public int sum(int... values) {
            int result = 0;
            for (int value : values) result += value;
            return result;
        }
        public int fail(int x) { throw new IllegalStateException("body"); }
        public static int invalid(int x) { return x; }
        public int score(int x) { return x + 50; }
    }
    public static final class Child extends Body {
        public int deferred(int x) { return x + 140; }
        public int implemented(int x) { return x + 150; }
        public static Object make() { return new Child(); }
        public int value(int x) { return x + 60; }
        public int inherited(int x) { return x + 110; }
        public int offset(int x) { return x + 80; }
        public int sum(int... values) { return -1; }
        public int fail(int x) { return -2; }
    }
    static void test(MethodHandles.Lookup l, Object o, Class<?> owner, String name) throws Throwable {
        Class<?> caller = l.lookupClass();
        try {
            MethodHandle h = l.findSpecial(owner, name, MethodType.methodType(int.class, int.class), caller);
            System.out.println(name + "/" + (h.type().parameterType(0) == caller) + "/" + (int)h.invoke(o, 2)
                + "/" + l.revealDirect(h).getReferenceKind()
                + "/" + (l.revealDirect(h).getDeclaringClass() == owner));
        } catch (ReflectiveOperationException | IllegalStateException e) {
            System.out.println(name + "/" + e.getClass().getName());
        }
    }
    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        byte[] body;
        try (InputStream in = DefinedSpecialProbe.class.getResourceAsStream("/special.bin")) {
            body = in.readAllBytes();
        }
        Class<?> intermediate;
        try (InputStream in = DefinedSpecialProbe.class.getResourceAsStream("/intermediate.bin")) {
            intermediate = lookup.defineClass(in.readAllBytes());
        }
        exercise(lookup.defineHiddenClass(body, true));
        Class<?> base = lookup.defineClass(body);
        MethodHandles.Lookup named = MethodHandles.privateLookupIn(base, lookup);
        exercise(named);
        test(named, base.getMethod("create").invoke(null), intermediate, "deferred");
        try (InputStream in = DefinedSpecialProbe.class.getResourceAsStream("/child.bin")) {
            Class<?> child = lookup.defineClass(in.readAllBytes());
            Object o = child.getMethod("make").invoke(null);
            System.out.println(base.getMethod("value", int.class).invoke(o, 2));
            test(named, o, base, "value");
            test(named, o, base, "secret");
            test(named, o, Parent.class, "value");
            MethodHandles.Lookup derived = MethodHandles.privateLookupIn(child, lookup);
            test(derived, o, base, "value");
            test(derived, o, base, "offset");
            test(derived, o, base, "invalid");
            test(derived, o, base, "missing");
            test(derived, o, base, "fail");
            test(derived, o, Ancestor.class, "implemented");
            test(derived, o, intermediate, "deferred");
            test(derived, o, Parent.class, "value");
            test(derived, o, Ancestor.class, "value");
            test(derived, o, Parent.class, "offset");
            test(derived, o, base, "inherited");
            test(derived, o, Ancestor.class, "inherited");
            test(derived, o, Contract.class, "score");
            MethodHandle sum = derived.findSpecial(base, "sum",
                MethodType.methodType(int.class, int[].class), child);
            System.out.println(sum.isVarargsCollector() + "/" + (int)sum.invoke(o, 1, 2, 3));
        }
    }
    static void exercise(MethodHandles.Lookup l) throws Throwable {
        Class<?> type = l.lookupClass();
        Object o = type.getMethod("create").invoke(null);
        test(l, o, type, "secret");
        test(l, o, type, "value");
        test(l, o, Parent.class, "value");
        test(l, o, Contract.class, "score");
        test(l, o, type, "missing");
        test(l, o, type, "inherited");
        test(l, o, Parent.class, "inherited");
        test(l, o, Ancestor.class, "value");
    }
}

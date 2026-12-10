import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.lang.reflect.Method;
import java.util.Arrays;

public final class FieldVarHandleProbe {
    public static class Base {
        public int inherited = 4;
        public int hidden = 5;
    }

    public static class Target extends Base {
        private String secret = "first";
        public String hidden = "text";
        public int count = 9;
        public final int fixed = 7;
        public static long shared = 11;
        public Integer boxed = 6;
        public Object object = 10;
        public static final String STATIC_FINAL = "constant";
    }

    static class HiddenTarget {
        public int value;
    }

    private interface Action {
        void run() throws Throwable;
    }

    private static void fails(String label, Action action, boolean message) {
        try {
            action.run();
            System.out.println(label + "=ok");
        } catch (Throwable error) {
            String detail = message ? error.getMessage() : null;
            if (detail != null) {
                String marker = "unnamed module @";
                int start = detail.indexOf(marker);
                if (start >= 0) {
                    int end = detail.indexOf(')', start);
                    detail = detail.substring(0, start + marker.length()) + "<id>" + detail.substring(end);
                }
            }
            System.out.println(label + "=" + error.getClass().getSimpleName()
                    + (message ? "|" + detail : ""));
        }
    }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandles.Lookup publicLookup = MethodHandles.publicLookup();
        Target target = new Target();
        VarHandle count = publicLookup.findVarHandle(Target.class, "count", int.class);
        System.out.println("count=" + (int) count.get(target) + "|" + (long) count.get((Object) target)
                + "|" + count.get(target) + "|" + count.varType());
        count.set(target, (byte) 12);
        count.set(target, Integer.valueOf(13));
        System.out.println("mutation=" + target.count + "|" + count.coordinateTypes());
        VarHandle secret = lookup.findVarHandle(Target.class, "secret", String.class);
        secret.set(target, "second");
        System.out.println("secret=" + (String) secret.get(target) + "|" + target.secret);
        VarHandle inherited = lookup.findVarHandle(Target.class, "inherited", int.class);
        VarHandle hidden = lookup.findVarHandle(Target.class, "hidden", int.class);
        System.out.println("hierarchy=" + (int) inherited.get(target) + "|" + (int) hidden.get(target)
                + "|" + inherited.coordinateTypes());
        fails("wrongOwner", () -> inherited.get(new Base()), false);
        VarHandle stat = lookup.findStaticVarHandle(Target.class, "shared", long.class);
        stat.set(75);
        System.out.println("static=" + (long) stat.get() + "|" + Target.shared + "|" + stat.coordinateTypes());
        VarHandle boxed = lookup.findVarHandle(Target.class, "boxed", Integer.class);
        boxed.set(target, 17);
        VarHandle object = lookup.findVarHandle(Target.class, "object", Object.class);
        System.out.println("boxing=" + (int) boxed.get(target) + "|" + (int) object.get(target));
        VarHandle fixed = lookup.findVarHandle(Target.class, "fixed", int.class);
        fails("final", () -> fixed.set(target, 4), false);
        VarHandle staticFinal = lookup.findStaticVarHandle(Target.class, "STATIC_FINAL", String.class);
        System.out.println("staticFinal=" + (String) staticFinal.get());
        fails("staticFinalWrite", () -> staticFinal.set("other"), false);
        fails("missing", () -> lookup.findVarHandle(Target.class, "absent", int.class), true);
        fails("typeMismatch", () -> lookup.findVarHandle(Target.class, "count", long.class), true);
        fails("staticWrong", () -> lookup.findVarHandle(Target.class, "shared", long.class), true);
        fails("instanceWrong", () -> lookup.findStaticVarHandle(Target.class, "count", int.class), true);
        fails("private", () -> publicLookup.findVarHandle(Target.class, "secret", String.class), true);
        fails("classAccess", () -> publicLookup.findVarHandle(HiddenTarget.class, "absent", int.class), true);
        fails("nullTarget", () -> count.get((Target) null), false);
        fails("wrongValue", () -> count.set(target, Long.valueOf(3L)), false);
        fails("wrongReturn", () -> { String wrong = (String) count.get(target); }, false);
        try {
            Method withExact = VarHandle.class.getMethod("withInvokeExactBehavior");
            VarHandle exact = (VarHandle) withExact.invoke(count);
            System.out.println("exact=" + (int) exact.get(target) + "|" + exact);
            fails("inexactReceiver", () -> { int ignored = (int) exact.get((Object) target); }, false);
            fails("inexactValue", () -> exact.set(target, (byte) 1), false);
        } catch (NoSuchMethodException expected) {
            System.out.println("exact=absent");
        }
        System.out.println("throws=" + Arrays.toString(MethodHandles.Lookup.class
                .getMethod("findVarHandle", Class.class, String.class, Class.class).getExceptionTypes()));
    }
}

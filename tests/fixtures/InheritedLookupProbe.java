import java.lang.invoke.*;

class LookupAncestor {
    static { System.out.println("ancestor init"); }
    protected static int scale(int n) { return n * 7; }
    int plus(int n) { return n + 11; }
    protected String tag() { return "tag"; }
    private String hidden() { return "hidden"; }
    public static Object value() { return "parent"; }
}
class LookupMiddle extends LookupAncestor {}
interface LookupDefault {
    default String text() { return "default"; }
}
interface LookupSubDefault extends LookupDefault {}
class LookupLeaf extends LookupMiddle implements LookupSubDefault {
    static { System.out.println("leaf init"); }
    public static String value() { return "child"; }
}

public class InheritedLookupProbe {
    private static final MethodHandles.Lookup LOOKUP = MethodHandles.lookup();
    private static final MethodType INT = MethodType.methodType(int.class, int.class);
    private static final MethodType TEXT = MethodType.methodType(String.class);

    static void check(MethodHandles.Lookup lookup, String name) throws Throwable {
        try {
            MethodHandle method = lookup.findVirtual(LookupLeaf.class, name, TEXT);
            MethodHandleInfo info = LOOKUP.revealDirect(method);
            System.out.println(info.getReferenceKind() + " " + info.getDeclaringClass().getName()
                    + " " + info.reflectAs(java.lang.reflect.Method.class, LOOKUP).getDeclaringClass().getName());
            System.out.println((String) method.invokeExact(new LookupLeaf()));
        } catch (ReflectiveOperationException ex) {
            System.out.println(ex.getClass().getName());
        }
    }
    public static void main(String[] args) throws Throwable {
        MethodHandle scale = LOOKUP.findStatic(LookupLeaf.class, "scale", INT);
        System.out.println("resolved");
        System.out.println((int) scale.invokeExact(3));
        MethodHandle plus = LOOKUP.findVirtual(LookupLeaf.class, "plus", INT);
        System.out.println(plus.type());
        System.out.println((int) plus.invokeExact(new LookupLeaf(), 8));
        check(LOOKUP, "tag");
        check(LOOKUP, "hidden");
        check(LOOKUP, "missing");
        check(LOOKUP, "text");
        MethodHandleInfo iface = LOOKUP.revealDirect(LOOKUP.findVirtual(LookupSubDefault.class, "text", TEXT));
        System.out.println(iface.getReferenceKind() + " " + iface.getDeclaringClass().getName());
        check(MethodHandles.publicLookup(), "tag");
        MethodHandle parent = LOOKUP.findStatic(LookupLeaf.class, "value", MethodType.methodType(Object.class));
        MethodHandle child = LOOKUP.findStatic(LookupLeaf.class, "value", TEXT);
        System.out.println((Object) parent.invokeExact());
        System.out.println((String) child.invokeExact());
    }
}

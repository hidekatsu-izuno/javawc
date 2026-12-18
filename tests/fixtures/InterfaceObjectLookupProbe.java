import java.lang.invoke.*;

public class InterfaceObjectLookupProbe {
    interface Marker {}
    static class Impl implements Marker {
        public String toString() { return "marker"; }
        public int hashCode() { return 42; }
    }
    static void check(String name, MethodType type) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        try {
            MethodHandle h = lookup.findVirtual(Marker.class, name, type);
            MethodHandleInfo info = lookup.revealDirect(h);
            System.out.println(name + " " + info.getDeclaringClass().getName() + " " +
                    info.getReferenceKind() + " " + h.type());
            Marker value = new Impl();
            if (name.equals("toString")) System.out.println((String) h.invokeExact(value));
            if (name.equals("hashCode")) System.out.println((int) h.invokeExact(value));
            if (name.equals("equals")) System.out.println((boolean) h.invokeExact(value, (Object) value));
        } catch (ReflectiveOperationException ex) {
            System.out.println(name + " " + ex.getClass().getName());
        }
    }
    public static void main(String[] args) throws Throwable {
        check("toString", MethodType.methodType(String.class));
        check("hashCode", MethodType.methodType(int.class));
        check("equals", MethodType.methodType(boolean.class, Object.class));
        check("getClass", MethodType.methodType(Class.class));
        check("clone", MethodType.methodType(Object.class));
        check("toString", MethodType.methodType(Object.class));
    }
}

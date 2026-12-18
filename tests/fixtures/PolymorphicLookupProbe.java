import java.lang.invoke.*;

public class PolymorphicLookupProbe {
    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.publicLookup();
        MethodType type = MethodType.methodType(int.class, int.class);
        MethodHandle id = MethodHandles.identity(int.class);
        MethodHandle exact = lookup.findVirtual(MethodHandle.class, "invokeExact", type);
        System.out.println(exact == MethodHandles.exactInvoker(type));
        System.out.println((int) exact.invokeExact(id, 42));
        MethodType wide = MethodType.methodType(long.class, byte.class);
        MethodHandle generic = lookup.findVirtual(MethodHandle.class, new String("invoke"), wide);
        System.out.println(generic == MethodHandles.invoker(wide));
        System.out.println((long) generic.invokeExact(id, (byte) 7));
        try {
            int ignored = (int) exact.invokeExact(MethodHandles.identity(long.class), 1);
            System.out.println(ignored);
        } catch (WrongMethodTypeException expected) {
            System.out.println("wrong type");
        }
        try {
            lookup.findStatic(MethodHandle.class, "invokeExact", type);
            System.out.println("unexpected static");
        } catch (ReflectiveOperationException expected) {
            System.out.println(expected.getClass().getName());
        }
        for (MethodHandle handle : new MethodHandle[] {exact, generic}) {
            MethodHandleInfo info = lookup.revealDirect(handle);
            System.out.println(info.getModifiers() + " " + info.isVarArgs() + " " + info.getDeclaringClass().getName());
            try {
                System.out.println(info.reflectAs(java.lang.reflect.Method.class, lookup));
            } catch (RuntimeException ex) {
                System.out.println(ex.getClass().getName());
            }
            System.out.println(info.getName() + " " + info.getReferenceKind() + " " + info.getMethodType());
        }
    }
}

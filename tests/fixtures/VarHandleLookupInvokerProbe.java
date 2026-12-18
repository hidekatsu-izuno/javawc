import java.lang.invoke.*;

public class VarHandleLookupInvokerProbe {
    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.publicLookup();
        VarHandle numbers = MethodHandles.arrayElementVarHandle(int[].class);
        int[] data = {4, 8};
        for (VarHandle.AccessMode mode : VarHandle.AccessMode.values()) {
            String name = mode.methodName();
            MethodType type = numbers.accessModeType(mode);
            MethodHandle handle = lookup.findVirtual(VarHandle.class, name, type);
            System.out.println(name + " " + handle.type() + " " +
                    (handle == MethodHandles.varHandleInvoker(mode, type)));
            if (mode == VarHandle.AccessMode.GET) {
                try {
                    System.out.println("exact " + lookup.revealDirect(MethodHandles.varHandleExactInvoker(mode, type)));
                } catch (IllegalArgumentException ex) {
                    System.out.println("exact indirect");
                }
                System.out.println((int) handle.invokeExact(numbers, data, 0));
            } else if (mode == VarHandle.AccessMode.SET) {
                handle.invokeExact(numbers, data, 1, 29);
            } else if (mode == VarHandle.AccessMode.GET_AND_ADD) {
                System.out.println((int) handle.invokeExact(numbers, data, 1, 5));
            }
            try {
                MethodHandleInfo info = lookup.revealDirect(handle);
                System.out.println(info + " " + info.getModifiers());
            } catch (IllegalArgumentException ex) {
                System.out.println("indirect");
            }
        }
        System.out.println(data[1]);
        System.out.println(lookup.findVirtual(VarHandle.class, "varType",
                MethodType.methodType(Class.class)).type());
        try {
            lookup.findVirtual(VarHandle.class, "missing", MethodType.methodType(void.class));
        } catch (NoSuchMethodException ex) {
            System.out.println("missing");
        }
    }
}

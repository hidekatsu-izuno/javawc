import java.lang.invoke.MethodHandles;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;

public final class LateProxyDefaultProbe {
    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        Class<?> parent = lookup.defineClass(LateObjectAllocationProbe.bytes("LateProxyDefaultParent"));
        Class<?> inherited = lookup.defineClass(LateObjectAllocationProbe.bytes("LateProxyDefaultChild"));
        Object proxy = Proxy.newProxyInstance(parent.getClassLoader(), new Class<?>[] {inherited},
                (receiver, method, values) -> method.isDefault()
                        ? InvocationHandler.invokeDefault(receiver, method, values)
                        : 4);
        System.out.println("late method " + ((LateProxyDefaultChild) proxy).multiply(3));
        System.out.println("late direct " + InvocationHandler.invokeDefault(
                proxy, parent.getMethod("multiply", int.class), (short) 7));
    }
}

interface LateProxyDefaultParent {
    int factor();

    default int multiply(int value) {
        return factor() * value;
    }
}

interface LateProxyDefaultChild extends LateProxyDefaultParent {}

import java.lang.invoke.VarHandle;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;

public class VarHandleFenceProbe {
    private static int value;
    private static volatile boolean ready;

    private static void publish() {
        value = 42;
        VarHandle.storeStoreFence();
        VarHandle.releaseFence();
        ready = true;
    }

    public static void main(String[] args) throws Exception {
        Thread writer = new Thread(VarHandleFenceProbe::publish);
        writer.start();
        while (!ready) Thread.yield();
        VarHandle.acquireFence();
        VarHandle.loadLoadFence();
        System.out.println(value);
        VarHandle.fullFence();
        writer.join();

        for (Method method : new Method[] {
                VarHandle.class.getDeclaredMethod("fullFence"),
                VarHandle.class.getDeclaredMethod("releaseFence"),
                VarHandle.class.getDeclaredMethod("storeStoreFence"),
                VarHandle.class.getDeclaredMethod("acquireFence"),
                VarHandle.class.getDeclaredMethod("loadLoadFence") }) {
            System.out.println(Modifier.toString(method.getModifiers()) + " "
                    + method.getReturnType().getName() + " " + method.getName());
            System.out.println(method.invoke(null));
        }
    }
}

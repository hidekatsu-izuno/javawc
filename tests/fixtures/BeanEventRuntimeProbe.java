import java.beans.EventHandler;
import java.lang.reflect.Proxy;

// Keep this archive separate from callers that prelink Runnable.class.
public class BeanEventRuntimeProbe {
    public int calls;

    public void ping() {
        System.out.println("ping " + ++calls);
    }

    public static void main(String[] args) throws Exception {
        Class<?> listener = Class.forName(args[0]);
        BeanEventRuntimeProbe target = new BeanEventRuntimeProbe();
        Runnable task = (Runnable) EventHandler.create(listener, target, "ping");
        System.out.println(task.getClass().getClassLoader() == Thread.currentThread().getContextClassLoader());
        System.out.println(((EventHandler) Proxy.getInvocationHandler(task)).getTarget() == target);
        task.run();
        task.run();
        System.out.println(target.calls);
    }
}

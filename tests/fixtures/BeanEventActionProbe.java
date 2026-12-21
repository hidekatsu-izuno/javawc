import java.beans.EventHandler;

public class BeanEventActionProbe {
    public interface Listener {
        void accept(String value);
    }

    public static class Parent {
        public static void ping() { System.out.println("ping"); }
        public void apply(String value) { System.out.println("apply " + value); }
        public void apply(String a, String b) { throw new AssertionError(); }
        public void collect(String first, String... rest) { throw new AssertionError(); }
    }

    public static class Target extends Parent {}

    public static void main(String[] args) {
        Target target = new Target();
        EventHandler.create(Listener.class, target, "ping").accept("ignored");
        Runnable action = EventHandler.create(Runnable.class, target, "ping");
        Thread thread = Thread.currentThread();
        ClassLoader previous = thread.getContextClassLoader();
        System.out.println(action.getClass().getClassLoader() == previous);
        action.run();
        try {
            thread.setContextClassLoader(null);
            Runnable fallback = EventHandler.create(Runnable.class, target, "ping");
            System.out.println(fallback.getClass().getClassLoader() == ClassLoader.getSystemClassLoader());
            System.out.println(action.getClass() == fallback.getClass());
        } finally {
            thread.setContextClassLoader(previous);
        }
        EventHandler.create(Listener.class, target, "apply", "").accept("one");
        // The finder can select the variadic overload, but Method.invoke
        // receives the original one-element argument array.
        try {
            EventHandler.create(Listener.class, target, "collect", "").accept("two");
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
            System.out.println(ex.getCause() == null ? "direct" : ex.getCause().getClass().getName());
        }
    }
}

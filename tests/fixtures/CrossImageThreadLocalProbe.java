package imagethread;

import java.util.function.Supplier;

public final class CrossImageThreadLocalProbe extends ClassLoader {
    public static final class Worker extends InheritableThreadLocal<Supplier<String>> {
        @Override
        protected Supplier<String> childValue(Supplier<String> parent) {
            String snapshot = parent.get();
            return () -> snapshot + " child";
        }

        public static ThreadLocal<Supplier<String>> install(
                ThreadLocal<Supplier<String>> local, String tag) {
            local.set(() -> tag + " set");
            Worker inherited = new Worker();
            inherited.set(() -> tag + " parent");
            return inherited;
        }

        public static ThreadLocal<Supplier<String>> supplied(String tag) {
            return ThreadLocal.withInitial(() -> {
                String name = Thread.currentThread().getName();
                return () -> tag + " initial " + name;
            });
        }

        public static String read(ThreadLocal<Supplier<String>> local) {
            return local.get().get();
        }
    }

    @SuppressWarnings("unchecked")
    public static void main(String[] args) throws Exception {
        Class<?> worker;
        try (var in = CrossImageThreadLocalProbe.class.getResourceAsStream("/worker.bin")) {
            byte[] bytes = in.readAllBytes();
            worker = new CrossImageThreadLocalProbe().defineClass(null, bytes, 0, bytes.length);
        }
        String prefix = args[0];
        ThreadLocal<Supplier<String>> local = new ThreadLocal<>();
        var inherited = (ThreadLocal<Supplier<String>>) worker.getMethod("install",
                ThreadLocal.class, String.class).invoke(null, local, prefix);
        System.out.println(local.get().get());
        local.set(() -> prefix + " reverse");
        System.out.println(worker.getMethod("read", ThreadLocal.class).invoke(null, local));
        var supplied = (ThreadLocal<Supplier<String>>) worker.getMethod("supplied",
                String.class).invoke(null, prefix);
        System.out.println(supplied.get().get());
        supplied.set(null);
        System.out.println("explicit null " + (supplied.get() == null));
        supplied.remove();
        System.out.println(supplied.get().get());
        Thread child = new Thread(() -> {
            System.out.println("isolated " + (local.get() == null));
            System.out.println(inherited.get().get());
            System.out.println(supplied.get().get());
        }, "worker");
        inherited.set(() -> prefix + " changed");
        child.start();
        child.join();
        System.out.println(inherited.get().get());
    }
}

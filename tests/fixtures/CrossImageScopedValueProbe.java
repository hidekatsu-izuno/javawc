package imagethread;

import java.util.function.Supplier;

public final class CrossImageScopedValueProbe extends ClassLoader {
    public static final class Worker {
        public static ScopedValue.Carrier create(ScopedValue<Supplier<String>> key,
                                                  ScopedValue<Supplier<String>> extra,
                                                  String tag) {
            return ScopedValue.where(key, () -> tag + " first")
                    .where(extra, () -> tag + " extra")
                    .where(key, () -> tag + " last");
        }

        public static String read(ScopedValue<Supplier<String>> key) {
            return key.get().get();
        }

        public static void enter(ScopedValue<Supplier<String>> key, Runnable callback) {
            String captured = read(key);
            try {
                ScopedValue.where(key, () -> captured + " inner").run(callback);
            } catch (IllegalStateException ex) {
                System.out.println("caught " + ex.getMessage());
            }
            System.out.println("restored " + read(key));
        }
    }

    public static void main(String[] args) throws Exception {
        Class<?> worker;
        try (var in = CrossImageScopedValueProbe.class.getResourceAsStream("/worker.bin")) {
            byte[] bytes = in.readAllBytes();
            worker = new CrossImageScopedValueProbe().defineClass(null, bytes, 0, bytes.length);
        }
        var key = ScopedValue.<Supplier<String>>newInstance();
        var extra = ScopedValue.<Supplier<String>>newInstance();
        var create = worker.getMethod("create", ScopedValue.class, ScopedValue.class, String.class);
        var carrier = (ScopedValue.Carrier) create.invoke(null, key, extra, "worker");
        System.out.println(carrier.get(key).get());
        System.out.println(carrier.get(extra).get());
        System.out.println(carrier.call(() -> key.get().get() + " / " + extra.get().get()));
        String tag = args[0];
        var outer = ScopedValue.where(key, () -> tag + " outer");
        var read = worker.getMethod("read", ScopedValue.class);
        var enter = worker.getMethod("enter", ScopedValue.class, Runnable.class);
        Runnable callback = () -> { throw new IllegalStateException(key.get().get()); };
        outer.call(() -> {
            System.out.println(read.invoke(null, key));
            enter.invoke(null, key, callback);
            System.out.println("after " + key.get().get());
            return null;
        });
        System.out.println("unbound " + !key.isBound() + " " + !extra.isBound());
    }
}

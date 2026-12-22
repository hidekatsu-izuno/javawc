package imagethread;

import java.io.InputStream;

public final class CrossImageThreadProbe extends ClassLoader {
    public static final class Worker {
        public static Thread create(String mode) {
            Runnable task = () -> {
                Thread current = Thread.currentThread();
                System.out.println("task " + mode + " " + current.getName() + " " + current.isVirtual());
                throw new IllegalArgumentException(mode);
            };
            Thread.UncaughtExceptionHandler handler = (thread, error) ->
                    System.out.println("caught " + mode + " " + (thread == Thread.currentThread()) + " " + error);
            if (mode.equals("direct")) {
                Thread thread = new Thread(task, mode);
                thread.setUncaughtExceptionHandler(handler);
                return thread;
            }
            if (mode.equals("platform")) {
                return Thread.ofPlatform().name(mode).uncaughtExceptionHandler(handler).unstarted(task);
            }
            return Thread.ofVirtual().name(mode).uncaughtExceptionHandler(handler).factory().newThread(task);
        }

        public static void execute(Thread thread) throws InterruptedException {
            thread.start();
            thread.join();
        }
    }

    public static void main(String[] args) throws Exception {
        Class<?> worker;
        try (InputStream in = CrossImageThreadProbe.class.getResourceAsStream("/worker.bin")) {
            byte[] bytes = in.readAllBytes();
            worker = new CrossImageThreadProbe().defineClass(null, bytes, 0, bytes.length);
        }
        var create = worker.getMethod("create", String.class);
        for (String mode : new String[]{"direct", "platform", "virtual"}) {
            Thread thread = (Thread) create.invoke(null, mode);
            thread.start();
            thread.join();
            System.out.println("joined " + mode + " " + thread.getState());
        }
        String tag = args[0];
        Thread thread = Thread.ofPlatform().name(tag).uncaughtExceptionHandler((t, e) ->
                System.out.println("reverse " + t.getName() + " " + e)).unstarted(() -> {
                    throw new IllegalStateException(tag);
                });
        worker.getMethod("execute", Thread.class).invoke(null, thread);
        System.out.println("joined reverse " + thread.getState());
    }
}

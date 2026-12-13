public class VirtualInitializationProbe {
    static class First { static int n = fail(); }
    static class Second { static int n = fail(); }
    static int fail() { throw new IllegalStateException("failed"); }
    static String running;
    static Throwable failure;

    static String state(Thread t) {
        String name = t.getName();
        String prefix = "VirtualThread[#" + t.threadId() + (name.isEmpty() ? "" : "," + name) + "]/";
        String text = t.toString();
        if (!text.startsWith(prefix)) throw new AssertionError(text);
        return text.substring(prefix.length());
    }

    static Throwable read(boolean first) {
        try {
            int value = first ? First.n : Second.n;
            throw new AssertionError(value);
        } catch (LinkageError error) {
            return error.getCause();
        }
    }

    static void check(boolean first) throws Exception {
        Thread.Builder builder = Thread.ofVirtual();
        if (!first) builder.name("東京");
        Thread worker = builder.unstarted(() -> {
            running = state(Thread.currentThread());
            failure = read(first);
        });
        System.out.println(state(worker));
        worker.start();
        worker.join();
        System.out.println(state(worker));
        System.out.println(failure);
        if (!running.startsWith("runnable@ForkJoinPool-") || !running.contains("-worker-"))
            throw new AssertionError(running);
        String carrier = running.substring("runnable@".length());
        Throwable saved = read(first);
        System.out.println(saved.getClass().getName());
        System.out.println(saved.getMessage().equals("Exception " + failure + " [in thread \"" + carrier + "\"]"));
    }

    public static void main(String[] args) throws Exception {
        check(true);
        check(false);
    }
}

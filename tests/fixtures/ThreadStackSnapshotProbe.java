import java.util.Map;

public final class ThreadStackSnapshotProbe {
    private static volatile boolean sleeping;
    private static volatile boolean spinning;
    private static volatile boolean stop;

    private static void sleepWorker() {
        sleeping = true;
        try {
            Thread.sleep(10000);
        } catch (InterruptedException expected) {
            // The main thread stops this worker after inspecting its frames.
        }
    }

    private static void loopWorker() {
        spinning = true;
        while (!stop) {
            Thread.yield();
        }
    }

    private static boolean hasFrame(StackTraceElement[] frames, String method) {
        if (frames == null) return false;
        for (StackTraceElement frame : frames) {
            if (frame != null
                && frame.getClassName().equals("ThreadStackSnapshotProbe")
                && frame.getMethodName().equals(method)
                && frame.getLineNumber() > 0) {
                return true;
            }
        }
        return false;
    }

    private static boolean self() {
        Thread current = Thread.currentThread();
        return hasFrame(current.getStackTrace(), "self")
            && hasFrame(Thread.getAllStackTraces().get(current), "self");
    }

    public static void main(String[] args) throws Exception {
        Thread sleeper = new Thread(ThreadStackSnapshotProbe::sleepWorker, "snapshot-sleeper");
        Thread spinner = new Thread(ThreadStackSnapshotProbe::loopWorker, "snapshot-spinner");
        System.out.println("unstarted=" + sleeper.getStackTrace().length
            + "/" + Thread.getAllStackTraces().containsKey(sleeper));
        System.out.println("self=" + self());
        sleeper.start();
        spinner.start();
        try {
            while (!sleeping || !spinning) {
                Thread.sleep(1);
            }
            Thread.sleep(5);
            Map<Thread, StackTraceElement[]> snapshot = Thread.getAllStackTraces();
            System.out.println("live=" + snapshot.containsKey(Thread.currentThread())
                + "/" + hasFrame(snapshot.get(sleeper), "sleepWorker")
                + "/" + hasFrame(snapshot.get(spinner), "loopWorker"));
            StackTraceElement[] direct = sleeper.getStackTrace();
            System.out.println("direct=" + hasFrame(direct, "sleepWorker"));
            for (int i = 0; i < direct.length; i++) direct[i] = null;
            System.out.println("copy=" + hasFrame(sleeper.getStackTrace(), "sleepWorker"));
        } finally {
            stop = true;
            sleeper.interrupt();
            spinner.join();
            sleeper.join();
        }
        System.out.println("terminated=" + sleeper.getStackTrace().length
            + "/" + Thread.getAllStackTraces().containsKey(spinner));
        System.out.println("type=" + Thread.class.getMethod("getAllStackTraces").getGenericReturnType());
    }
}

import java.util.concurrent.TimeUnit;

public class ProcessTimedWaitProbe {
    public static void main(String[] args) throws Exception {
        boolean duration;
        try {
            Process.class.getDeclaredMethod("waitFor", java.time.Duration.class);
            duration = true;
        } catch (NoSuchMethodException expected) {
            duration = false;
        }
        if (duration != Boolean.parseBoolean(args[0])) throw new AssertionError("Duration availability");
        Process child = new ProcessBuilder("cat").start();
        try {
            System.out.println("negative=" + child.waitFor(Long.MIN_VALUE, TimeUnit.DAYS));
            System.out.println("zero=" + child.waitFor(0, TimeUnit.SECONDS));
            System.out.println("timeout=" + child.waitFor(20, TimeUnit.MILLISECONDS));
            child.getOutputStream().close();
            System.out.println("exit=" + child.waitFor(Long.MAX_VALUE, TimeUnit.DAYS));
            System.out.println("done=" + child.waitFor(0, TimeUnit.NANOSECONDS));
            try {
                child.waitFor(0, null);
                throw new AssertionError("null TimeUnit");
            } catch (NullPointerException expected) {
                System.out.println("unit");
            }
        } finally {
            child.destroyForcibly();
        }
    }
}

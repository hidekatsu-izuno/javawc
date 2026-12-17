import java.time.Duration;

public class ProcessDurationWaitProbe {
    public static void main(String[] args) throws Exception {
        Process child = new ProcessBuilder("cat").start();
        try {
            System.out.println("negative=" + child.waitFor(Duration.ofSeconds(-1)));
            System.out.println("timeout=" + child.waitFor(Duration.ofMillis(20)));
            child.getOutputStream().close();
            System.out.println("exit=" + child.waitFor(Duration.ofSeconds(Long.MAX_VALUE)));
            System.out.println("done=" + child.waitFor(Duration.ZERO));
            try {
                child.waitFor(null);
                throw new AssertionError("null Duration");
            } catch (NullPointerException expected) {
                System.out.println("duration");
            }
        } finally {
            child.destroyForcibly();
        }
    }
}

import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

public class ProcessOnExitProbe {
    public static void main(String[] args) throws Exception {
        try {
            ProcessHandle.current().onExit();
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage());
        }
        // Keep stdin open until both registrations are observable.
        Process child = new ProcessBuilder("cat").start();
        try {
            ProcessHandle handle = child.toHandle();
            CompletableFuture<ProcessHandle> handleExit = handle.onExit();
            CompletableFuture<Process> processExit = child.onExit();
            CompletableFuture<Process> cancelled = child.onExit();
            System.out.println(cancelled.cancel(true));
            System.out.println(cancelled.isCancelled());
            Thread.sleep(20);
            System.out.println(child.isAlive() && !processExit.isDone() && !handleExit.isDone());
            child.getOutputStream().close();
            System.out.println(handleExit.get(10, TimeUnit.SECONDS).equals(handle));
            System.out.println(processExit.get(10, TimeUnit.SECONDS) == child);
            System.out.println(child.exitValue());
            System.out.println(child.onExit().join() == child);
            System.out.println(handle.onExit().join().equals(handle));
            System.out.println(cancelled.isCancelled());
        } finally {
            child.destroyForcibly();
        }
    }
}

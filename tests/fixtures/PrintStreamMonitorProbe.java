import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.util.concurrent.CountDownLatch;

public class PrintStreamMonitorProbe {
    static class Destination extends ByteArrayOutputStream {
        PrintStream stream;
        boolean wrote;
        boolean locked;

        public void write(int b) {
            wrote = true;
            locked = Thread.holdsLock(stream);
            super.write(b);
        }
    }

    static class Failure extends Exception {
        final CountDownLatch started = new CountDownLatch(1);
        final Thread other;
        volatile boolean finished;

        Failure(PrintStream stream) {
            setStackTrace(new StackTraceElement[0]);
            other = new Thread(() -> {
                started.countDown();
                stream.print("after");
                finished = true;
            });
        }

        public String toString() {
            other.start();
            try {
                started.await();
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
            while (other.getState() == Thread.State.RUNNABLE) Thread.yield();
            return finished ? "interleaved" : "trace";
        }
    }

    static void exercise(boolean subclass) throws Exception {
        Destination bytes = new Destination();
        PrintStream stream = subclass ? new PrintStream(bytes) {} : new PrintStream(bytes);
        bytes.stream = stream;
        stream.write(65);
        System.out.println(bytes.wrote + "/" + bytes.locked + "/" + Thread.holdsLock(stream));
        bytes.reset();
        Failure failure = new Failure(stream);
        failure.printStackTrace(stream);
        failure.other.join();
        System.out.println(bytes.toString());
    }

    public static void main(String[] args) throws Exception {
        exercise(false);
        exercise(true);
    }
}

import java.util.concurrent.CountDownLatch;

@SuppressWarnings("removal")
public class ThreadInspectionProbe extends Thread implements Cloneable {
    static final class MeasuredGroup extends ThreadGroup {
        int counts;
        int enumerations;
        MeasuredGroup() { super("isolated"); }
        @Override public int activeCount() {
            counts++;
            return super.activeCount();
        }
        @Override public int enumerate(Thread[] threads) {
            enumerations++;
            return super.enumerate(threads);
        }
    }

    void checkClone() {
        try { super.clone(); throw new AssertionError(); }
        catch (CloneNotSupportedException expected) { System.out.println("clone rejected"); }
    }

    static void inspect() {
        Thread.currentThread().checkAccess();
        Thread[] array = new Thread[3];
        System.out.println(Thread.activeCount() + " " + Thread.enumerate(array));
        System.out.println((array[0] == Thread.currentThread() || array[1] == Thread.currentThread()) + " " + (array[2] == null));
        System.out.println(Thread.enumerate(new Thread[0]));
        try { Thread.enumerate(null); throw new AssertionError(); }
        catch (NullPointerException expected) { System.out.println("null"); }
    }

    static void trace() {
        Thread.dumpStack();
        StackTraceElement[] frames = Thread.currentThread().getStackTrace();
        for (StackTraceElement frame : frames) {
            System.out.println(frame.getClassName() + "." + frame.getMethodName());
        }
    }

    public static void main(String[] args) throws Exception {
        new ThreadInspectionProbe().checkClone();
        MeasuredGroup group = new MeasuredGroup();
        ThreadGroup subgroup = new ThreadGroup(group, "child");
        CountDownLatch ready = new CountDownLatch(1);
        CountDownLatch finish = new CountDownLatch(1);
        Thread worker = new Thread(subgroup, () -> {
            ready.countDown();
            try { finish.await(); }
            catch (InterruptedException e) { throw new AssertionError(e); }
        });
        Thread reader = new Thread(group, ThreadInspectionProbe::inspect);
        worker.start();
        ready.await();
        try { reader.start(); reader.join(); } finally { finish.countDown(); }
        worker.join();
        System.out.println(group.counts + " " + group.enumerations);
        trace();
    }
}

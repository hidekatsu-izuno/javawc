import java.lang.management.ManagementFactory;
import java.lang.management.ThreadMXBean;
import java.util.concurrent.CountDownLatch;

public class InitializationCycleProbe {
    static final CountDownLatch started = new CountDownLatch(2);
    static class A {
        static int value = rendezvous() + B.value;
    }
    static class B {
        static int value = rendezvous() + A.value;
    }

    static int rendezvous() {
        started.countDown();
        try {
            started.await();
        } catch (InterruptedException e) {
            throw new AssertionError(e);
        }
        return 1;
    }

    public static void main(String[] args) throws InterruptedException {
        ThreadMXBean bean = ManagementFactory.getThreadMXBean();
        Thread a = new Thread(() -> System.out.println(A.value));
        Thread b = new Thread(() -> System.out.println(B.value));
        a.setDaemon(true);
        b.setDaemon(true);
        a.start();
        b.start();
        started.await();
        Thread.sleep(30);
        System.out.println(a.getState());
        System.out.println(b.getState());
        System.out.println(bean.findMonitorDeadlockedThreads() == null);
        System.out.println(bean.findDeadlockedThreads() == null);
        for (java.lang.management.ThreadInfo info :
                bean.getThreadInfo(new long[] {a.getId(), b.getId()}, true, true)) {
            System.out.println(info.getLockedMonitors().length);
            System.out.println(info.getLockInfo() == null);
        }
    }
}

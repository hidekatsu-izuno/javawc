import java.util.concurrent.locks.LockSupport;

public class LockSupportBlockerProbe {
    public static void main(String[] args) {
        Thread current = Thread.currentThread();
        Object marker = new Object();
        LockSupport.setCurrentBlocker(marker);
        System.out.println(LockSupport.getBlocker(current) == marker);
        LockSupport.unpark(current);
        LockSupport.park();
        System.out.println(LockSupport.getBlocker(current) == marker);
        LockSupport.parkNanos(new Object(), 0);
        System.out.println(LockSupport.getBlocker(current) == marker);
        LockSupport.parkUntil(new Object(), System.currentTimeMillis() - 100);
        System.out.println(LockSupport.getBlocker(current) == null);
        LockSupport.setCurrentBlocker(marker);
        LockSupport.setCurrentBlocker(null);
        System.out.println(LockSupport.getBlocker(current) == null);
    }
}

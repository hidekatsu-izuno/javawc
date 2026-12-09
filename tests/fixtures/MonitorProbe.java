public class MonitorProbe {
    synchronized int nested(int depth) {
        return Thread.holdsLock(this) ? 1 + (depth == 0 ? 0 : nested(depth - 1)) : 0;
    }

    synchronized void failed() {
        System.out.println(Thread.holdsLock(this));
        throw new IllegalStateException("test");
    }

    static synchronized String staticLock() {
        return Thread.holdsLock(MonitorProbe.class) ? "class held" : "class unlocked";
    }

    public static void main(String[] args) {
        MonitorProbe probe = new MonitorProbe();
        Object other = new Object();
        int[] array = { 1 };
        System.out.println(Thread.holdsLock(probe));
        synchronized (array) {
            System.out.println(Thread.holdsLock(array));
            synchronized (probe) {
                System.out.println(probe.nested(2));
                synchronized (other) {
                    System.out.println(Thread.holdsLock(probe) + " " + Thread.holdsLock(other));
                }
                System.out.println(Thread.holdsLock(probe) + " " + Thread.holdsLock(other));
            }
            System.out.println(Thread.holdsLock(probe) + " " + Thread.holdsLock(array));
        }
        System.out.println(Thread.holdsLock(array));
        try {
            probe.failed();
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage() + " " + Thread.holdsLock(probe));
        }
        try {
            synchronized (probe) {
                throw new IllegalStateException("block");
            }
        } catch (IllegalStateException expected) {
            System.out.println(expected.getMessage() + " " + Thread.holdsLock(probe));
        }
        System.out.println(staticLock());
        System.out.println(Thread.holdsLock(MonitorProbe.class));
        try {
            synchronized (args.length == 0 ? null : args) {
                System.out.println("entered");
            }
        } catch (NullPointerException expected) {
            System.out.println("null monitor");
        }
    }
}

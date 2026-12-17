import java.util.concurrent.TimeUnit;
import java.util.concurrent.locks.*;

public class StampedLockProbe {
    static void show(StampedLock lock) {
        System.out.println(lock.isWriteLocked() + ":" + lock.isReadLocked() + ":" +
                lock.getReadLockCount() + ":" + lock.toString().substring(lock.toString().indexOf('[')));
    }
    public static void main(String[] args) throws Exception {
        StampedLock lock = new StampedLock();
        long first = lock.tryOptimisticRead();
        System.out.println(StampedLock.isOptimisticReadStamp(first));
        long read = lock.tryConvertToReadLock(first);
        long other = lock.readLock();
        System.out.println(StampedLock.isReadLockStamp(read) + ":" + lock.validate(first));
        show(lock);
        System.out.println(lock.tryConvertToWriteLock(read) == 0);
        System.out.println(lock.tryWriteLock(0, TimeUnit.SECONDS) == 0);
        lock.unlock(other);
        long write = lock.tryConvertToWriteLock(read);
        System.out.println(StampedLock.isWriteLockStamp(write) + ":" + lock.validate(first));
        System.out.println(lock.tryOptimisticRead() == 0 && lock.tryReadLock() == 0);
        show(lock);
        read = lock.tryConvertToReadLock(write);
        System.out.println(lock.validate(first) + ":" + lock.validate(read));
        long optimistic = lock.tryConvertToOptimisticRead(read);
        System.out.println(StampedLock.isLockStamp(optimistic) + ":" + lock.validate(optimistic));
        try { lock.unlockWrite(write); } catch (IllegalMonitorStateException expected) {
            System.out.println("stale");
        }
        for (int i = 0; i < 140; i++) lock.readLock();
        show(lock);
        int n = 0;
        while (lock.tryUnlockRead()) n++;
        System.out.println(n);
        ReadWriteLock views = lock.asReadWriteLock();
        System.out.println(views.readLock() == lock.asReadLock());
        System.out.println(views.writeLock() == lock.asWriteLock());
        views.readLock().lockInterruptibly();
        System.out.println(views.writeLock().tryLock());
        views.readLock().unlock();
        views.writeLock().lock();
        System.out.println(views.readLock().tryLock(0, TimeUnit.SECONDS));
        views.writeLock().unlock();
        try { views.writeLock().newCondition(); } catch (UnsupportedOperationException expected) {
            System.out.println("no condition");
        }
        Thread.currentThread().interrupt();
        try { lock.writeLockInterruptibly(); } catch (InterruptedException expected) {
            System.out.println("interrupted " + Thread.interrupted());
        }
        show(lock);
    }
}

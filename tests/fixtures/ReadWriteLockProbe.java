import java.util.Collection;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.locks.Lock;
import java.util.concurrent.locks.ReadWriteLock;
import java.util.concurrent.locks.ReentrantReadWriteLock;

public final class ReadWriteLockProbe {
    private static final class InspectableLock extends ReentrantReadWriteLock {
        InspectableLock(boolean fair) {
            super(fair);
        }

        Collection<Thread> readers() {
            return getQueuedReaderThreads();
        }

        Collection<Thread> writers() {
            return getQueuedWriterThreads();
        }
    }

    private static void await(CountDownLatch latch) {
        try {
            latch.await();
        } catch (InterruptedException failure) {
            throw new AssertionError(failure);
        }
    }

    private static void awaitQueued(ReentrantReadWriteLock lock, Thread thread) {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
        while (!lock.hasQueuedThread(thread)) {
            if (System.nanoTime() >= deadline) {
                throw new AssertionError("thread did not queue: " + thread.getName());
            }
            Thread.yield();
        }
    }

    public static void main(String[] args) throws Exception {
        InspectableLock lock = new InspectableLock(true);
        ReadWriteLock throughInterface = lock;
        Lock read = throughInterface.readLock();
        ReentrantReadWriteLock.WriteLock write = lock.writeLock();
        System.out.println("views " + (read == lock.readLock()) + " "
                + (write == throughInterface.writeLock()) + " " + lock.isFair());
        read.lock();
        read.lock();
        System.out.println("read " + lock.getReadHoldCount() + " " + lock.getReadLockCount()
                + " " + write.tryLock());
        read.unlock();
        CountDownLatch readerEntered = new CountDownLatch(1);
        CountDownLatch releaseReader = new CountDownLatch(1);
        Thread firstReader = new Thread(() -> {
            read.lock();
            readerEntered.countDown();
            await(releaseReader);
            read.unlock();
        }, "shared");
        firstReader.start();
        await(readerEntered);
        System.out.println("shared " + lock.getReadHoldCount() + " " + lock.getReadLockCount());

        CountDownLatch writerEntered = new CountDownLatch(1);
        CountDownLatch releaseWriter = new CountDownLatch(1);
        Thread writer = new Thread(() -> {
            write.lock();
            write.lock();
            writerEntered.countDown();
            await(releaseWriter);
            write.unlock();
            read.lock();
            write.unlock();
            System.out.println("downgraded " + lock.getReadHoldCount()
                    + " " + write.isHeldByCurrentThread());
            read.unlock();
        }, "writer");
        writer.start();
        awaitQueued(lock, writer);

        CountDownLatch readerBarged = new CountDownLatch(1);
        CountDownLatch finishSecondReader = new CountDownLatch(1);
        boolean[] barged = {false};
        Thread secondReader = new Thread(() -> {
            barged[0] = read.tryLock();
            if (barged[0]) {
                read.unlock();
            }
            readerBarged.countDown();
            read.lock();
            await(finishSecondReader);
            read.unlock();
        }, "queued reader");
        secondReader.start();
        await(readerBarged);
        awaitQueued(lock, secondReader);
        System.out.println("queued " + lock.hasQueuedThreads() + " " + lock.getQueueLength()
                + " " + lock.readers().contains(secondReader) + " " + lock.writers().contains(writer)
                + " " + barged[0]);

        releaseReader.countDown();
        firstReader.join();
        read.unlock();
        await(writerEntered);
        System.out.println("exclusive " + lock.isWriteLocked() + " " + read.tryLock()
                + " " + lock.getReadLockCount() + " " + write.getHoldCount());
        releaseWriter.countDown();
        writer.join();
        finishSecondReader.countDown();
        secondReader.join();
        System.out.println("released " + lock.isWriteLocked() + " " + lock.getReadLockCount()
                + " " + lock.getQueueLength());

        write.lock();
        boolean[] elapsed = {true};
        Thread timed = new Thread(() -> {
            try {
                elapsed[0] = read.tryLock(15, TimeUnit.MILLISECONDS);
            } catch (InterruptedException failure) {
                throw new AssertionError(failure);
            }
        }, "timed");
        timed.start();
        timed.join();
        System.out.println("timed " + elapsed[0] + " " + write.getHoldCount()
                + " " + lock.isWriteLockedByCurrentThread());
        write.unlock();

        Thread.currentThread().interrupt();
        try {
            write.lockInterruptibly();
            throw new AssertionError("expected interrupt");
        } catch (InterruptedException expected) {
            System.out.println("interrupted " + Thread.currentThread().isInterrupted());
        }
        try {
            read.unlock();
            throw new AssertionError("expected unmatched read unlock");
        } catch (IllegalMonitorStateException expected) {
            System.out.println("unmatched " + expected.getMessage());
        }
        try {
            read.newCondition();
            throw new AssertionError("read lock returned a condition");
        } catch (UnsupportedOperationException expected) {
            System.out.println("read condition");
        }
    }
}

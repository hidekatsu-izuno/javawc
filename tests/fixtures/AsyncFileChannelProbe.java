import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.channels.AsynchronousFileChannel;
import java.nio.channels.CompletionHandler;
import java.nio.channels.FileLock;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;
import java.util.Collection;
import java.util.EnumSet;
import java.util.List;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.TimeUnit;

import static java.nio.file.StandardOpenOption.*;

public final class AsyncFileChannelProbe {
    interface Action {
        void run() throws Exception;
    }

    private static final class Queue implements ExecutorService {
        Runnable queued;
        boolean rejects;

        @Override public void execute(Runnable task) {
            if (rejects)
                throw new RejectedExecutionException();
            if (queued != null)
                throw new AssertionError("unexpected second task");
            queued = task;
        }

        void run() {
            Runnable task = queued;
            queued = null;
            task.run();
        }

        @Override public void shutdown() {}
        @Override public List<Runnable> shutdownNow() { throw new UnsupportedOperationException(); }
        @Override public boolean isShutdown() { return false; }
        @Override public boolean isTerminated() { return false; }
        @Override public boolean awaitTermination(long wait, TimeUnit unit) { return false; }
        @Override public <T> Future<T> submit(Callable<T> task) { throw new UnsupportedOperationException(); }
        @Override public <T> Future<T> submit(Runnable task, T result) { throw new UnsupportedOperationException(); }
        @Override public Future<?> submit(Runnable task) { throw new UnsupportedOperationException(); }
        @Override public <T> List<Future<T>> invokeAll(Collection<? extends Callable<T>> tasks) { throw new UnsupportedOperationException(); }
        @Override public <T> List<Future<T>> invokeAll(Collection<? extends Callable<T>> tasks, long wait, TimeUnit unit) { throw new UnsupportedOperationException(); }
        @Override public <T> T invokeAny(Collection<? extends Callable<T>> tasks) { throw new UnsupportedOperationException(); }
        @Override public <T> T invokeAny(Collection<? extends Callable<T>> tasks, long wait, TimeUnit unit) { throw new UnsupportedOperationException(); }
    }

    private static final class Completion<T> implements CompletionHandler<T, Object> {
        final Object expected;
        Object attachment;
        T result;
        Throwable error;
        Thread thread;
        volatile boolean done;

        Completion(Object expected) {
            this.expected = expected;
        }

        @Override public void completed(T result, Object attachment) {
            this.result = result;
            finish(attachment);
        }

        @Override public void failed(Throwable error, Object attachment) {
            this.error = error;
            finish(attachment);
        }

        void finish(Object attachment) {
            if (done)
                throw new AssertionError("duplicate completion");
            this.attachment = attachment;
            this.thread = Thread.currentThread();
            this.done = true;
        }

        boolean matchesAttachment() {
            return done && attachment == expected;
        }

        void await() throws InterruptedException {
            for (int attempt = 0; attempt < 1000 && !done; attempt++)
                Thread.sleep(1);
            if (!done)
                throw new AssertionError("completion did not run");
        }
    }

    private static void failure(String label, Action action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (ExecutionException error) {
            System.out.println(label + " " + error.getClass().getSimpleName() + " " + error.getCause().getClass().getSimpleName());
        } catch (Exception error) {
            System.out.println(label + " " + error);
        }
    }

    private static void file(Path path) throws Exception {
        try (AsynchronousFileChannel channel = AsynchronousFileChannel.open(path, CREATE_NEW, READ, WRITE);
             AsynchronousFileChannel peer = AsynchronousFileChannel.open(path, READ, WRITE)) {
            ByteBuffer source = ByteBuffer.wrap(new byte[] {90, 65, 66, 67, 68, 90}, 1, 4).slice();
            Future<Integer> write = channel.write(source, 0);
            System.out.println("write " + write.get() + " " + write.get() + " " + source.position()
                    + " " + write.isDone() + " " + write.isCancelled());
            ByteBuffer target = ByteBuffer.allocateDirect(6);
            target.position(1);
            target.limit(4);
            Future<Integer> read = channel.read(target, 1);
            System.out.println("read " + read.get() + " " + target.position()
                    + " " + target.get(1) + " " + target.get(3));
            System.out.println("eof " + channel.read(ByteBuffer.allocate(4), 10).get()
                    + " " + channel.read(ByteBuffer.allocate(0), 10).get());
            failure("negative", () -> channel.read(target, -1));
            failure("readonly", () -> channel.read(target.asReadOnlyBuffer(), 0));
            try (FileLock lock = channel.tryLock(0, 12, false)) {
                System.out.println("lock " + (lock.channel() == null) + " " + (lock.acquiredBy() == channel));
                failure("overlap", () -> peer.tryLock(2, 2, true));
            }
            try (FileLock lock = peer.tryLock(2, 2, true)) {
                System.out.println("shared " + lock.isShared() + " " + lock.isValid());
            }
            System.out.println("truncate " + (channel.truncate(3) == channel) + " " + channel.size());
            channel.force(false);
            channel.close();
            failure("closed future", () -> channel.read(ByteBuffer.allocate(1), 0).get());
            failure("closed lock", channel::tryLock);
            System.out.println("closed " + channel.isOpen());
        }
    }

    private static void executor(Path path) throws Exception {
        Queue queue = new Queue();
        try (AsynchronousFileChannel channel = AsynchronousFileChannel.open(path, EnumSet.of(READ, WRITE), queue)) {
            ByteBuffer target = ByteBuffer.wrap(new byte[5], 1, 3);
            Future<Integer> pending = channel.read(target, 0);
            System.out.println("queued " + (queue.queued != null) + " " + pending.isDone());
            failure("timeout", () -> pending.get(0, TimeUnit.NANOSECONDS));
            Thread.currentThread().interrupt();
            failure("interrupted get", pending::get);
            System.out.println("interrupt cleared " + Thread.currentThread().isInterrupted());
            queue.run();
            System.out.println("completed " + pending.get(5, TimeUnit.SECONDS) + " " + target.position()
                    + " " + Arrays.toString(target.array()));

            ByteBuffer source = ByteBuffer.wrap(new byte[] {42});
            Future<Integer> cancelled = channel.write(source, 0);
            System.out.println("cancel " + cancelled.cancel(false) + " " + cancelled.isDone()
                    + " " + cancelled.isCancelled() + " " + cancelled.cancel(false));
            queue.run();
            failure("cancelled get", cancelled::get);
            ByteBuffer content = ByteBuffer.allocate(3);
            Future<Integer> remains = channel.read(content, 0);
            queue.run();
            System.out.println("content " + remains.get() + " " + source.position() + " "
                    + Arrays.toString(content.array()));
        }
    }

    private static void closeWithPendingRead(Path path) throws Exception {
        Queue queue = new Queue();
        try (AsynchronousFileChannel channel = AsynchronousFileChannel.open(path, EnumSet.of(READ, WRITE), queue)) {
            ByteBuffer buffer = ByteBuffer.allocate(1);
            Future<Integer> pending = channel.read(buffer, 0);
            channel.close();
            System.out.println("closed pending " + pending.isDone() + " " + (queue.queued != null));
            failure("before task executes", () -> pending.get(0, TimeUnit.NANOSECONDS));
            queue.run();
            failure("after task executes", pending::get);
            Future<Integer> after = channel.read(buffer, 0);
            System.out.println("submitted closed " + after.isDone() + " " + (queue.queued != null));
            failure("submitted closed", after::get);
        }
    }

    private static void callbacks(Path path) throws Exception {
        Queue queue = new Queue();
        Object attachment = new Object();
        try (AsynchronousFileChannel channel = AsynchronousFileChannel.open(path, EnumSet.of(READ, WRITE), queue)) {
            ByteBuffer target = ByteBuffer.allocate(2);
            Completion<Integer> read = new Completion<>(attachment);
            channel.read(target, 1, attachment, read);
            System.out.println("queued callback " + (queue.queued != null) + " " + read.done);
            queue.run();
            System.out.println("read callback " + read.result + " " + read.matchesAttachment()
                    + " " + (read.thread == Thread.currentThread()) + " " + target.position());

            ByteBuffer source = ByteBuffer.wrap(new byte[] {99});
            Completion<Integer> write = new Completion<>(null);
            channel.write(source, 2, null, write);
            queue.run();
            System.out.println("write callback " + write.result + " " + write.matchesAttachment()
                    + " " + source.position());

            Future<Integer> zero = channel.write(ByteBuffer.allocate(0), 0);
            System.out.println("empty future " + zero.get() + " " + (queue.queued == null));
            failure("null callback", () -> channel.read(target, -1, attachment, null));
            channel.close();
            Completion<Integer> closed = new Completion<>(attachment);
            channel.write(source, 0, attachment, closed);
            System.out.println("queued closed callback " + (queue.queued != null) + " " + closed.done);
            queue.run();
            System.out.println("closed callback " + closed.error.getClass().getSimpleName()
                    + " " + closed.matchesAttachment());
        }
        try (AsynchronousFileChannel channel = AsynchronousFileChannel.open(path, READ, WRITE)) {
            Completion<Integer> read = new Completion<>(attachment);
            channel.read(ByteBuffer.allocate(1), 0, attachment, read);
            read.await();
            System.out.println("default callback " + read.result + " " + read.matchesAttachment()
                    + " " + (read.thread != Thread.currentThread()) + " " + read.thread.isDaemon());
        }
    }

    private static void lockFutures(Path path) throws Exception {
        Queue queue = new Queue();
        Object attachment = new Object();
        try (AsynchronousFileChannel channel = AsynchronousFileChannel.open(path, EnumSet.of(READ, WRITE), queue);
             AsynchronousFileChannel peer = AsynchronousFileChannel.open(path, READ, WRITE)) {
            Future<FileLock> queued = channel.lock(20, 10, true);
            System.out.println("queued lock " + queued.isDone() + " " + (queue.queued != null));
            failure("reserved lock overlap", () -> peer.tryLock(22, 1, false));
            failure("lock timeout", () -> queued.get(0, TimeUnit.NANOSECONDS));
            queue.run();
            try (FileLock lock = queued.get()) {
                System.out.println("lock result " + (lock.acquiredBy() == channel) + " " + (lock.channel() == null)
                        + " " + lock.position() + " " + lock.size() + " " + lock.isShared() + " " + lock.isValid());
            }
            Completion<FileLock> callback = new Completion<>(attachment);
            channel.lock(attachment, callback);
            queue.run();
            try (FileLock lock = callback.result) {
                System.out.println("lock callback " + callback.matchesAttachment() + " " + lock.size());
            }
            try (FileLock lock = peer.lock().get()) {
                System.out.println("default lock " + (lock.acquiredBy() == peer) + " " + lock.isValid());
            }
            queue.rejects = true;
            failure("reject lock", () -> channel.lock(20, 10, true));
            try (FileLock lock = peer.tryLock(20, 10, false)) {
                System.out.println("rejected lock released " + lock.isValid());
            }
            queue.rejects = false;
            Future<FileLock> cancelled = channel.lock(20, 10, true);
            System.out.println("force cancel lock " + cancelled.cancel(true) + " " + channel.isOpen());
            queue.run();
            failure("cancelled lock", cancelled::get);
            failure("closed lock future", () -> channel.lock().get());
            try (FileLock lock = peer.tryLock(20, 10, false)) {
                System.out.println("cancelled lock released " + lock.isValid());
            }
        }
    }

    private static void contention() throws Exception {
        Path path = Paths.get("lock.bin");
        try (AsynchronousFileChannel channel = AsynchronousFileChannel.open(path, READ, WRITE);
             AsynchronousFileChannel peer = AsynchronousFileChannel.open(Paths.get("hardlink.bin"), READ, WRITE);
             AsynchronousFileChannel closing = AsynchronousFileChannel.open(path, READ, WRITE)) {
            Future<FileLock> waits = channel.lock(0, 8, false);
            failure("external timeout", () -> waits.get(40, TimeUnit.MILLISECONDS));
            failure("external pending overlap", () -> peer.tryLock(0, 8, false));
            try (OutputStream marker = Files.newOutputStream(Paths.get("unlock.marker"))) {
                marker.write(1);
            }
            try (FileLock lock = waits.get(4, TimeUnit.SECONDS)) {
                System.out.println("external acquired " + lock.isValid());
            }

            Future<FileLock> closes = closing.lock(20, 8, false);
            failure("close pending timeout", () -> closes.get(40, TimeUnit.MILLISECONDS));
            closing.close();
            failure("external closed", () -> closes.get(4, TimeUnit.SECONDS));
            System.out.println("external lock still held " + (peer.tryLock(20, 8, false) == null));

            Completion<FileLock> cancelled = new Completion<>(null);
            channel.lock(40, 8, false, null, cancelled);
            channel.close();
            cancelled.await();
            System.out.println("external callback " + cancelled.error.getClass().getSimpleName()
                    + " " + cancelled.matchesAttachment());
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 0 && args[0].equals("contention")) {
            contention();
            return;
        }
        Path path = Paths.get("async.bin");
        file(path);
        executor(path);
        closeWithPendingRead(path);
        callbacks(path);
        lockFutures(path);
        failure("append", () -> AsynchronousFileChannel.open(path, APPEND));
    }
}

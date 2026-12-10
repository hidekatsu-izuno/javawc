import java.io.IOException;
import java.io.OutputStream;
import java.nio.channels.FileChannel;
import java.nio.channels.FileLock;
import java.nio.channels.OverlappingFileLockException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;

import static java.nio.file.StandardOpenOption.*;

public final class FileChannelLockProbe {
    private static final Path PATH = Paths.get("lock.bin");

    interface Action {
        void run() throws Exception;
    }

    private static final class CustomLock extends FileLock {
        private boolean valid = true;

        CustomLock(FileChannel owner, long position, long size) {
            super(owner, position, size, false);
        }

        @Override public boolean isValid() {
            return valid;
        }

        @Override public void release() {
            valid = false;
        }
    }

    private static final class Waiter extends Thread {
        final FileChannel channel;
        final long position;
        volatile boolean started;
        String result;

        Waiter(FileChannel channel, long position) {
            this.channel = channel;
            this.position = position;
        }

        @Override public void run() {
            started = true;
            try (FileLock acquired = channel.lock(position, 8, false)) {
                result = "acquired " + acquired.isValid();
            } catch (IOException error) {
                result = error.getClass().getSimpleName() + " interrupted=" + isInterrupted()
                        + " channelOpen=" + channel.isOpen();
            }
        }
    }

    private static void attempt(String name, Action action) {
        try {
            action.run();
            System.out.println(name + " ok");
        } catch (Exception error) {
            System.out.println(name + " " + error);
        }
    }

    private static void core() throws IOException {
        try (FileChannel first = FileChannel.open(PATH, CREATE, READ, WRITE);
             FileChannel second = FileChannel.open(PATH, READ, WRITE);
             FileChannel read = FileChannel.open(PATH, READ);
             FileChannel write = FileChannel.open(PATH, WRITE)) {
            attempt("null owner", () -> System.out.println(new CustomLock(null, 0, 0)));
            CustomLock custom = new CustomLock(first, 2, 5);
            System.out.println("custom " + (custom.channel() == first)
                    + " " + (custom.acquiredBy() == first) + " " + custom.overlaps(6, 2));
            custom.close();
            System.out.println("custom closed " + custom.isValid());

            attempt("negative position", () -> first.tryLock(-1, 1, false));
            attempt("negative size", () -> first.tryLock(0, -1, false));
            attempt("overflow", () -> first.tryLock(Long.MAX_VALUE, 1, false));
            attempt("read mode before bounds", () -> read.tryLock(-1, 1, false));
            attempt("write mode before bounds", () -> write.tryLock(-1, 1, true));
            attempt("custom negative position", () -> new CustomLock(first, -1, 1));
            attempt("custom negative size", () -> new CustomLock(first, 0, -1));
            attempt("custom overflowing size", () -> new CustomLock(first, Long.MAX_VALUE, 1));

            try (FileLock all = first.lock()) {
                System.out.println("whole " + all.position() + " " + all.size()
                        + " " + all.isShared() + " " + all.isValid());
                attempt("whole overlap", () -> second.tryLock(900, 10, true));
            }
            try (FileLock shared = read.tryLock(50, 10, true);
                 FileLock adjacent = write.tryLock(60, 10, false)) {
                System.out.println("adjacent " + shared.isShared() + " " + adjacent.isShared());
                attempt("same JVM shared overlap", () -> second.tryLock(51, 1, true));
            }

            FileLock zero = first.tryLock(10, 0, true);
            System.out.println("zero " + zero + " " + zero.overlaps(0, 10)
                    + " " + zero.overlaps(11, 1) + " " + zero.overlaps(Long.MAX_VALUE, 2));
            attempt("zero overlap", () -> {
                try (FileLock nested = second.tryLock(11, 1, true)) {
                    System.out.println("nested " + nested);
                }
            });
            zero.release();
            zero.release();
            System.out.println("released " + zero);

            FileLock untilClose = first.tryLock(20, 10, false);
            first.close();
            System.out.println("channel close " + untilClose.isValid());
            attempt("release after close", zero::release);
            attempt("closed before bounds", () -> first.tryLock(-1, 1, false));
            try (FileLock later = second.tryLock(20, 10, false)) {
                System.out.println("released by close " + later.isValid());
            }

            Thread.currentThread().interrupt();
            try (FileLock interruptedTry = second.tryLock()) {
                System.out.println("try while interrupted " + interruptedTry.isValid()
                        + " " + Thread.currentThread().isInterrupted());
            }
            attempt("invalid interrupt", () -> second.lock(-1, 1, false));
            System.out.println("after invalid " + second.isOpen()
                    + " " + Thread.currentThread().isInterrupted());
            attempt("pre-interrupted", () -> second.lock(0, 1, false));
            System.out.println("after interrupted " + second.isOpen() + " " + Thread.interrupted());
        }
    }

    private static void awaitReservation(Waiter waiter, FileChannel peer) throws Exception {
        long timeout = System.nanoTime() + 3_000_000_000L;
        while (System.nanoTime() < timeout) {
            if (waiter.started) {
                try (FileLock provisional = peer.tryLock(waiter.position, 8, false)) {
                    if (provisional != null)
                        throw new IOException("external lock was lost");
                } catch (OverlappingFileLockException reached) {
                    return;
                }
            }
            Thread.sleep(1);
        }
        throw new IOException("lock reservation did not appear");
    }

    // Contention mode uses lock.bin and a hard link held by an external process.
    // It releases the range at zero when unlock.marker appears and keeps ranges at 20 and 40 locked.
    private static void contention() throws Exception {
        try (FileChannel channel = FileChannel.open(PATH, READ, WRITE);
             FileChannel peer = FileChannel.open(Paths.get("hardlink.bin"), READ, WRITE);
             FileChannel closes = FileChannel.open(PATH, READ, WRITE);
             FileChannel interrupts = FileChannel.open(PATH, READ, WRITE)) {
            System.out.println("external busy " + (peer.tryLock(0, 8, false) == null));
            Waiter waits = new Waiter(channel, 0);
            waits.start();
            awaitReservation(waits, peer);
            System.out.println("pending overlap across hardlink");
            try (OutputStream marker = Files.newOutputStream(Paths.get("unlock.marker"))) {
                marker.write(1);
            }
            waits.join();
            System.out.println("resumed " + waits.result);

            Waiter closed = new Waiter(closes, 20);
            closed.start();
            awaitReservation(closed, peer);
            closes.close();
            closed.join();
            System.out.println("closed " + closed.result);
            System.out.println("closed reservation removed " + (peer.tryLock(20, 8, false) == null));

            Waiter interrupted = new Waiter(interrupts, 40);
            interrupted.start();
            awaitReservation(interrupted, peer);
            interrupted.interrupt();
            interrupted.join();
            System.out.println("interrupted " + interrupted.result);
            System.out.println("interrupt reservation removed " + (peer.tryLock(40, 8, false) == null));
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length == 0)
            core();
        else
            contention();
    }
}

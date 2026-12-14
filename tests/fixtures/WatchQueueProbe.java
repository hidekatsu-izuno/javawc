import java.nio.file.*;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import static java.nio.file.StandardWatchEventKinds.*;

public class WatchQueueProbe {
    static final String LIMIT = "jdk.nio.file.WatchService.maxEventsPerPoll";

    static void waitForCloseOrInterrupt(boolean close, boolean timed) throws Exception {
        try (WatchService service = FileSystems.getDefault().newWatchService()) {
            Thread waiter = Thread.currentThread();
            CountDownLatch start = new CountDownLatch(1);
            Thread worker = new Thread(() -> {
                try {
                    start.await();
                    Thread.sleep(20);
                    if (close) service.close();
                    else waiter.interrupt();
                } catch (Exception ex) {
                    throw new AssertionError(ex);
                }
            });
            worker.start();
            start.countDown();
            try {
                if (timed) service.poll(5, TimeUnit.SECONDS);
                else service.take();
                throw new AssertionError();
            } catch (ClosedWatchServiceException expected) {
                if (!close) throw expected;
                System.out.println("closed/" + timed);
            } catch (InterruptedException expected) {
                if (close) throw expected;
                System.out.println("interrupted/" + timed + "/" + Thread.interrupted());
            }
            worker.join();
        }
    }

    static void show(WatchKey key) {
        List<WatchEvent<?>> events = key.pollEvents();
        System.out.println("size=" + events.size());
        for (WatchEvent<?> e : events)
            System.out.println(e.kind() + "/" + e.context() + "/" + e.count());
    }

    public static void main(String[] args) throws Exception {
        System.setProperty(LIMIT, "0x3");
        waitForCloseOrInterrupt(false, false);
        waitForCloseOrInterrupt(false, true);
        waitForCloseOrInterrupt(true, false);
        waitForCloseOrInterrupt(true, true);
        Path dir = Files.createDirectory(Paths.get("queue"));
        Path a = Files.createFile(dir.resolve("a"));
        Path b = Files.createFile(dir.resolve("b"));
        Path marker = Files.createDirectory(Paths.get("marker"));
        WatchService watcher = FileSystems.getDefault().newWatchService();
        WatchKey key = dir.register(watcher, ENTRY_MODIFY);
        WatchKey fence = marker.register(watcher, ENTRY_CREATE);
        Files.write(a, new byte[]{1}, StandardOpenOption.APPEND);
        Files.write(b, new byte[]{1}, StandardOpenOption.APPEND);
        Files.write(a, new byte[]{2}, StandardOpenOption.APPEND);
        // The second key fires only after the poller processed all earlier writes.
        Files.createFile(marker.resolve("end"));
        if (watcher.take() != key || watcher.take() != fence) throw new AssertionError();
        show(key);
        key.reset();
        Files.write(b, new byte[]{2}, StandardOpenOption.APPEND);
        if (watcher.take() != key) throw new AssertionError();
        watcher.close();
        show(key);
        System.out.println(key.reset());
        Thread.currentThread().interrupt();
        try {
            watcher.take();
            throw new AssertionError();
        } catch (ClosedWatchServiceException expected) {
            System.out.println("closed first/" + Thread.interrupted());
        }
        try {
            watcher.poll(0, null);
            throw new AssertionError();
        } catch (ClosedWatchServiceException expected) {
            System.out.println("closed first/null");
        }
        System.setProperty(LIMIT, "20");
        try (WatchService next = FileSystems.getDefault().newWatchService()) {
            WatchKey second = dir.register(next, ENTRY_CREATE);
            WatchKey last = marker.register(next, ENTRY_CREATE);
            for (int i = 0; i < 5; i++) Files.createFile(dir.resolve("entry" + i));
            Files.createFile(marker.resolve("done"));
            if (next.take() != second || next.take() != last) throw new AssertionError();
            show(second);
            second.reset();
            Files.createFile(dir.resolve("last"));
            if (next.take() != second) throw new AssertionError();
            second.cancel();
            show(second);
        }
    }
}

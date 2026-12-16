import java.nio.file.*;
import java.util.List;
import java.util.concurrent.TimeUnit;
import static java.nio.file.StandardWatchEventKinds.*;

// javawc pumps inotify synchronously. Fill the kernel queue before the
// first poll and keep the Java event-list limit above the kernel limit.
public class WatchOverflowProbe {
    static void overflow(WatchKey key) {
        List<WatchEvent<?>> events = key.pollEvents();
        if (events.size() != 1) throw new AssertionError("batch size " + events.size());
        WatchEvent<?> event = events.get(0);
        if (event.kind() != OVERFLOW || event.context() != null || event.count() != 1)
            throw new AssertionError("expected one kernel overflow");
        if (!key.reset()) throw new AssertionError("invalidated after overflow");
    }

    public static void main(String[] args) throws Exception {
        int limit = Integer.parseInt(args[0]);
        System.setProperty("jdk.nio.file.WatchService.maxEventsPerPoll", Integer.toString(limit + 16));
        Path active = Files.createDirectory(Paths.get("active"));
        Path quiet = Files.createDirectory(Paths.get("quiet"));
        Path cancelled = Files.createDirectory(Paths.get("cancelled"));
        Path a = Files.createFile(active.resolve("a"));
        Path b = active.resolve("b");
        try (WatchService service = FileSystems.getDefault().newWatchService()) {
            WatchKey first = active.register(service, ENTRY_CREATE, ENTRY_DELETE);
            WatchKey second = quiet.register(service, ENTRY_CREATE);
            WatchKey removed = cancelled.register(service, ENTRY_CREATE);
            removed.cancel();
            // Each rename produces MOVED_FROM and MOVED_TO on a single directory.
            for (int i = 0; i <= limit / 2; i++) {
                Files.move(a, b);
                Path swap = a;
                a = b;
                b = swap;
            }
            if (service.poll(5, TimeUnit.SECONDS) != first) throw new AssertionError("active key");
            // Do not detach the first batch until the overflow record has been read.
            if (service.poll(5, TimeUnit.SECONDS) != second) throw new AssertionError("quiet key");
            overflow(first);
            overflow(second);
            if (service.poll() != null || !removed.pollEvents().isEmpty())
                throw new AssertionError("duplicate or cancelled key");
            Files.createFile(quiet.resolve("after"));
            if (service.poll(5, TimeUnit.SECONDS) != second) throw new AssertionError("lost key");
            List<WatchEvent<?>> next = second.pollEvents();
            if (next.size() != 1 || next.get(0).kind() != ENTRY_CREATE ||
                    !"after".equals(next.get(0).context().toString()))
                throw new AssertionError("failed to resume");
        }
    }
}

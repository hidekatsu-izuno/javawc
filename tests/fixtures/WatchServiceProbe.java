import java.io.IOException;
import java.nio.file.*;
import java.util.List;
import java.util.concurrent.TimeUnit;
import static java.nio.file.StandardWatchEventKinds.*;

public class WatchServiceProbe {
    static final class CustomKind implements WatchEvent.Kind<Path> {
        public String name() { return "ENTRY_CREATE"; }
        public Class<Path> type() { return Path.class; }
    }
    static void invalid(Path dir, WatchService service, WatchEvent.Kind<?>... kinds) throws Exception {
        try {
            dir.register(service, kinds);
            throw new AssertionError("invalid kind accepted");
        } catch (UnsupportedOperationException | IllegalArgumentException | NullPointerException e) {
            System.out.println(e.getClass().getSimpleName() + "/" + e.getMessage());
        }
    }

    static void event(WatchService service, WatchKey expected, WatchEvent.Kind<Path> kind, String file)
            throws Exception {
        WatchKey key = service.poll(2, TimeUnit.SECONDS);
        if (key != expected) throw new AssertionError("wrong key");
        List<WatchEvent<?>> events = key.pollEvents();
        boolean found = false;
        for (WatchEvent<?> e : events) {
            if (e.kind() != kind || e.count() < 1 || !(e.context() instanceof Path)) throw new AssertionError();
            Path context = (Path) e.context();
            if (context.isAbsolute() || !file.equals(context.toString())) throw new AssertionError();
            found = true;
        }
        if (!found) throw new AssertionError("missing event");
        System.out.println(kind.name() + "/" + file + "/" + key.reset());
    }
    public static void main(String[] args) throws Exception {
        FileSystem fs = FileSystems.getDefault();
        WatchService service = fs.newWatchService();
        if (args.length != 0) {
            try {
                Paths.get("outside").register(service, ENTRY_CREATE);
                throw new AssertionError("unconfined watch");
            } catch (AccessDeniedException expected) {
                System.out.println("outside denied");
            }
            service.close();
            return;
        }
        Path dir = Files.createDirectory(Paths.get("watched"));
        Path file = dir.resolve("sample-あ");
        System.out.println(ENTRY_CREATE + "/" + (ENTRY_CREATE.type() == Path.class) + "/" + (OVERFLOW.type() == Object.class));
        invalid(dir, service, OVERFLOW);
        invalid(dir, service, ENTRY_CREATE, null);
        invalid(dir, service, new CustomKind());
        WatchKey key = dir.register(service, ENTRY_CREATE, ENTRY_DELETE);
        System.out.println(key.isValid() + "/" + (key.watchable() == dir) + "/" + (service.poll() == null));
        System.out.println(service.poll(3, TimeUnit.MILLISECONDS) == null);
        Files.write(file, new byte[]{65});
        event(service, key, ENTRY_CREATE, "sample-あ");
        System.out.println(dir.register(service, new WatchEvent.Kind<?>[] {ENTRY_MODIFY},
                new WatchEvent.Modifier[0]) == key);
        Files.write(file, new byte[]{66}, StandardOpenOption.APPEND);
        event(service, key, ENTRY_MODIFY, "sample-あ");
        try {
            file.register(service, ENTRY_CREATE);
            throw new AssertionError();
        } catch (NotDirectoryException expected) {
            System.out.println("not directory");
        }
        dir.register(service, ENTRY_DELETE);
        Files.delete(file);
        event(service, key, ENTRY_DELETE, "sample-あ");
        try {
            dir.register(service, OVERFLOW);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("bad events");
        }
        key.cancel();
        System.out.println(key.isValid() + "/" + key.reset());
        WatchKey replacement = dir.register(service, ENTRY_CREATE);
        System.out.println(replacement != key);
        Files.createFile(dir.resolve("next"));
        WatchKey ready = service.poll(2, TimeUnit.SECONDS);
        if (ready != replacement) throw new AssertionError();
        System.out.println(ready.reset());
        System.out.println(service.take() == ready);
        System.out.println(ready.pollEvents().size());
        Thread.currentThread().interrupt();
        try {
            service.take();
            throw new AssertionError();
        } catch (InterruptedException expected) {
            System.out.println("interrupted/" + Thread.interrupted());
        }
        service.close();
        service.close();
        System.out.println(replacement.isValid());
        try {
            service.poll();
            throw new AssertionError();
        } catch (ClosedWatchServiceException expected) {
            System.out.println("closed");
        }
        try {
            dir.register(service, ENTRY_CREATE);
            throw new AssertionError();
        } catch (ClosedWatchServiceException expected) {
            System.out.println("cannot register");
        }
    }
}

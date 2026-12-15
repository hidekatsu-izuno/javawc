import com.sun.nio.file.ExtendedCopyOption;
import com.sun.nio.file.ExtendedOpenOption;
import com.sun.nio.file.ExtendedWatchEventModifier;
import com.sun.nio.file.SensitivityWatchEventModifier;
import java.nio.file.*;
import java.util.concurrent.TimeUnit;
import static java.nio.file.StandardWatchEventKinds.ENTRY_CREATE;

@SuppressWarnings("removal")
public class ExtendedWatchProbe {
    public static void main(String[] args) throws Exception {
        for (ExtendedOpenOption value : ExtendedOpenOption.values()) {
            OpenOption option = ExtendedOpenOption.valueOf(value.name());
            if (option != value) throw new AssertionError();
            System.out.println(value.ordinal() + "/" + value.name());
        }
        CopyOption copy = ExtendedCopyOption.valueOf("INTERRUPTIBLE");
        System.out.println(copy == ExtendedCopyOption.values()[0]);
        WatchEvent.Modifier tree = ExtendedWatchEventModifier.valueOf("FILE_TREE");
        System.out.println(tree == ExtendedWatchEventModifier.values()[0]);
        Path dir = Files.createDirectory(Paths.get("watched"));
        WatchEvent.Kind<?>[] kinds = {ENTRY_CREATE};
        try (WatchService service = dir.getFileSystem().newWatchService()) {
            WatchKey first = null;
            for (SensitivityWatchEventModifier hint : SensitivityWatchEventModifier.values()) {
                WatchEvent.Modifier modifier = SensitivityWatchEventModifier.valueOf(hint.name());
                System.out.println(modifier.name() + "/" + hint.sensitivityValueInSeconds());
                WatchKey key = dir.register(service, kinds, modifier);
                if (first == null) first = key;
                if (key != first) throw new AssertionError("duplicate watch");
            }
            WatchEvent.Modifier high = SensitivityWatchEventModifier.HIGH;
            try {
                dir.register(service, kinds, high, tree);
                throw new AssertionError("FILE_TREE accepted on Linux");
            } catch (UnsupportedOperationException expected) {
                System.out.println("tree rejected");
            }
            try {
                dir.register(service, kinds, high, null);
                throw new AssertionError("null modifier accepted");
            } catch (NullPointerException expected) {
                System.out.println("null rejected");
            }
            if (dir.register(service, kinds, high, SensitivityWatchEventModifier.LOW) != first)
                throw new AssertionError("multiple hints");
            Files.createFile(dir.resolve("file"));
            WatchKey ready = service.poll(2, TimeUnit.SECONDS);
            if (ready == null || ready != first) throw new AssertionError("missing event");
            WatchEvent<?> event = ready.pollEvents().get(0);
            System.out.println(event.kind().name() + "/" + event.context());
        }
    }
}

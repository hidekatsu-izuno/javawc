import java.nio.file.Files;
import java.nio.file.NoSuchFileException;
import java.nio.file.NotDirectoryException;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Spliterator;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public class FilesListProbe {
    public static void main(String[] args) throws Exception {
        Path directory = Paths.get(args[0]);
        int[] closed = {0};
        Stream<Path> source = Files.list(directory);
        try (Stream<Path> listing = source.onClose(() -> ++closed[0])) {
            System.out.println("list=" + listing.map(path -> path.getFileName().toString())
                    .sorted().collect(Collectors.joining(",")));
        }
        source.close();
        System.out.println("closed=" + closed[0]);

        try (Stream<Path> listing = Files.list(directory)) {
            Spliterator<Path> split = listing.spliterator();
            System.out.println("shape=" + listing.isParallel() + "/"
                    + (split.characteristics() & Spliterator.DISTINCT) + "/"
                    + (split.estimateSize() == Long.MAX_VALUE));
        }

        try (Stream<Path> listing = Files.list(directory)) {
            System.out.println("shortCircuit=" + listing.limit(1).count());
        }

        try {
            Files.list(directory.resolve("absent"));
        } catch (NoSuchFileException expected) {
            System.out.println("missing=" + Paths.get(expected.getFile()).getFileName());
        }
        try {
            Files.list(directory.resolve("first.txt"));
        } catch (NotDirectoryException expected) {
            System.out.println("nondirectory=" + Paths.get(expected.getFile()).getFileName());
        }
    }
}

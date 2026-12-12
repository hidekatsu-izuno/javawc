import java.io.UncheckedIOException;
import java.nio.file.*;
import java.util.Iterator;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public class FilesFindProbe {
    static void paths(Stream<Path> source) {
        try (Stream<Path> entries = source) {
            System.out.println(entries.map(p -> p.getFileName().toString())
                .sorted().collect(Collectors.joining(",")));
        }
    }

    public static void main(String[] args) throws Exception {
        Path root = Paths.get(args[0]);
        paths(Files.find(root, 0, (p, a) -> a.isDirectory()));
        paths(Files.find(root, 1, (p, a) -> a.isRegularFile()));
        paths(Files.find(root, 8, (p, a) -> a.isRegularFile() && a.size() == 0));
        paths(Files.find(root, 2, (p, a) -> a.isSymbolicLink()));
        paths(Files.find(root.resolve("alias"), 8, (p, a) -> a.isRegularFile(),
                         FileVisitOption.FOLLOW_LINKS));
        paths(Files.find(root.resolve("broken"), 1, (p, a) -> a.isSymbolicLink(),
                         FileVisitOption.FOLLOW_LINKS));

        int[] calls = {0};
        try (Stream<Path> entries = Files.find(root, 8, (p, a) -> {
            calls[0]++;
            return true;
        })) {
            System.out.println("before " + calls[0]);
            Iterator<Path> iterator = entries.iterator();
            System.out.println(iterator.hasNext() + " " + iterator.hasNext() + " "
                    + iterator.next().equals(root) + " " + calls[0]);
        }
        try (Stream<Path> entries = Files.find(root, 0, (p, a) -> {
            throw new IllegalArgumentException("matcher");
        })) {
            System.out.println("created");
            entries.count();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try (Stream<Path> entries = Files.find(root.resolve("cycle"), 8, (p, a) -> false,
                                               FileVisitOption.FOLLOW_LINKS)) {
            entries.count();
        } catch (UncheckedIOException error) {
            System.out.println(error.getCause().getClass().getSimpleName());
        }
        try {
            Files.find(root, -1, (p, a) -> true);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }
}

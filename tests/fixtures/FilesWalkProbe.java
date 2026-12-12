import java.io.UncheckedIOException;
import java.nio.file.*;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public class FilesWalkProbe {
    private static void paths(Stream<Path> source) {
        try (Stream<Path> entries = source) {
            System.out.println(entries.map(path -> path.getFileName().toString())
                    .sorted().collect(Collectors.joining(",")));
        }
    }

    public static void main(String[] args) throws Exception {
        Path root = Paths.get(args[0]);
        paths(Files.walk(root));
        paths(Files.walk(root, 0));
        paths(Files.walk(root, 1));
        paths(Files.walk(root.resolve("plain")));
        paths(Files.walk(root.resolve("alias"), FileVisitOption.FOLLOW_LINKS));
        paths(Files.walk(root.resolve("broken"), FileVisitOption.FOLLOW_LINKS));
        try (Stream<Path> entries = Files.walk(root, FileVisitOption.FOLLOW_LINKS)) {
            System.out.println(entries.limit(1).count());
        }
        try (Stream<Path> entries = Files.walk(root.resolve("cycle"), FileVisitOption.FOLLOW_LINKS)) {
            System.out.println(entries.count());
        } catch (UncheckedIOException ex) {
            System.out.println(ex.getCause().getClass().getSimpleName());
        }
        try { Files.walk(root.resolve("missing")); throw new AssertionError(); }
        catch (NoSuchFileException ex) { System.out.println(ex.getClass().getSimpleName()); }
        try { Files.walk(root, -1); throw new AssertionError(); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
        try { Files.walk(root, new FileVisitOption[]{null}); throw new AssertionError(); }
        catch (NullPointerException ex) { System.out.println(ex.getClass().getSimpleName()); }
    }
}

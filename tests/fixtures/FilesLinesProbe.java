import java.io.BufferedReader;
import java.io.UncheckedIOException;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public class FilesLinesProbe {
    public static void main(String[] args) throws Exception {
        Path root = Paths.get(args[0]);
        Path text = root.resolve("first.txt");
        int[] closed = {0};
        Stream<String> lines = Files.lines(text).onClose(() -> closed[0]++);
        try (Stream<String> mapped = lines.map(s -> "[" + s + "]")) {
            System.out.println(mapped.collect(Collectors.joining("|")));
            System.out.println("before close " + closed[0]);
        }
        lines.close();
        System.out.println("closed " + closed[0]);
        try (Stream<String> latin = Files.lines(root.resolve("latin"), StandardCharsets.ISO_8859_1)) {
            System.out.println(latin.limit(1).findFirst().get());
        }

        Charset pairs = Charset.forName("X-Pairs");
        Path binary = root.resolve("pairs");
        try (BufferedReader reader = Files.newBufferedReader(binary, pairs)) {
            System.out.println(reader.readLine());
        }
        System.out.println(Files.readAllLines(binary, pairs));
        try (Stream<String> custom = Files.lines(binary, pairs)) {
            System.out.println(custom.collect(Collectors.joining("/")));
        }
        try (Stream<String> broken = Files.lines(root.resolve("broken"), pairs)) {
            System.out.println("opened");
            broken.count();
        } catch (UncheckedIOException error) {
            System.out.println(error.getCause().getClass().getSimpleName());
        }
        try (Stream<String> ignored = Files.lines(root.resolve("missing"))) {
            throw new AssertionError("missing path");
        } catch (NoSuchFileException expected) {
            System.out.println("missing");
        }
        try (Stream<String> empty = Files.lines(root.resolve("empty"))) {
            System.out.println(empty.count());
        }
    }
}

import java.io.File;
import java.io.IOException;
import java.nio.channels.ReadableByteChannel;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Scanner;

public class ScannerFilesProbe {
    static void scan(Scanner scanner) {
        try (Scanner s = scanner) {
            while (s.hasNext()) System.out.println(s.next());
            IOException failure = s.ioException();
            System.out.println(failure == null ? "ok" : failure.getClass().getName());
        }
    }

    public static void main(String[] args) throws IOException {
        File file = new File("data");
        Path path = file.toPath();
        scan(new Scanner(file));
        scan(new Scanner(path));
        ReadableByteChannel channel = Files.newByteChannel(path);
        scan(new Scanner(channel));
        System.out.println(channel.isOpen());
        File wide = new File("wide");
        scan(new Scanner(wide, "UTF-16LE"));
        scan(new Scanner(wide.toPath(), "UTF-16LE"));
        scan(new Scanner(Files.newByteChannel(wide.toPath()), "UTF-16LE"));
        File bad = new File("bad");
        scan(new Scanner(bad, "UTF-8"));
        scan(new Scanner(bad.toPath(), "UTF-8"));
        scan(new Scanner(Files.newByteChannel(bad.toPath()), "UTF-8"));
        File missing = new File("missing");
        try { new Scanner(missing); }
        catch (IOException e) { System.out.println(e.getClass().getName()); }
        try { new Scanner(missing.toPath()); }
        catch (IOException e) { System.out.println(e.getClass().getName()); }
        try { new Scanner(file, "no-such-encoding"); }
        catch (IllegalArgumentException e) { System.out.println(e.getClass().getName()); }
    }
}

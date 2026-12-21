import java.net.URI;
import java.nio.channels.SeekableByteChannel;
import java.nio.file.*;
import java.util.*;
import static java.nio.file.StandardOpenOption.*;

public class ZipOpenOptionsProbe {
    enum Custom implements OpenOption { UNKNOWN }

    static void test(Path file, OpenOption... options) throws Exception {
        Files.write(file, new byte[]{42, 43});
        Set<OpenOption> set = new HashSet<>(Arrays.asList(options));
        try (SeekableByteChannel channel = Files.newByteChannel(file, set)) {
            System.out.println("opened " + channel.position() + " " + channel.size());
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
        System.out.println(Files.exists(file) ? Files.size(file) : -1);
    }

    public static void main(String[] args) throws Exception {
        Path archive = Paths.get("options.zip");
        URI uri = URI.create("jar:" + archive.toUri());
        try (FileSystem fs = FileSystems.newFileSystem(uri, Collections.singletonMap("create", "true"))) {
            Path file = fs.getPath("a");
            test(file, READ, APPEND);
            test(file, APPEND, TRUNCATE_EXISTING);
            test(file, READ, WRITE);
            test(file, WRITE, DELETE_ON_CLOSE, SYNC, DSYNC, SPARSE);
            test(file, READ, (OpenOption)null);
            test(file, WRITE, Custom.UNKNOWN);
            test(file, Custom.UNKNOWN);
            test(file, READ, LinkOption.NOFOLLOW_LINKS);
        }
        Files.delete(archive);
    }
}

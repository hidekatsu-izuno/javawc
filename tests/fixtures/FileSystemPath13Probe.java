import java.nio.file.FileSystems;
import java.util.Map;

public class FileSystemPath13Probe extends FileSystemPathProbe {
    public static void main(String[] args) throws Exception {
        FileSystemPathProbe.main(args);
        mode = "open";
        check(FileSystems.newFileSystem(input));
        expected = Map.of("opaque", "value");
        check(FileSystems.newFileSystem(input, expected));
        mode = "retry";
        check(FileSystems.newFileSystem(input, expected, loader));
    }
}

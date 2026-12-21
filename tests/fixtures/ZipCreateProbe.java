import java.net.URI;
import java.nio.file.*;
import java.util.*;

public class ZipCreateProbe {
    public static void main(String[] args) throws Exception {
        int index = 0;
        for (Object flag : new Object[]{"true", Boolean.TRUE, "TRUE", Boolean.FALSE, "false"}) {
            Path file = Paths.get("created-" + index++ + ".zip");
            URI uri = URI.create("jar:" + file.toUri());
            for (boolean force64 : new boolean[]{false, true}) {
                Map<String,Object> env = new HashMap<>();
                env.put("create", flag);
                env.put("forceZIP64End", "true".equals(flag) ? Boolean.valueOf(force64) : String.valueOf(force64));
                try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
                    System.out.println(index + " " + Files.isDirectory(fs.getPath("/")) + " " + Files.size(file));
                } catch (Exception failure) {
                    System.out.println(index + " " + failure.getClass().getSimpleName());
                }
                if (Files.exists(file)) {
                    byte[] bytes = Files.readAllBytes(file);
                    try (FileSystem again = FileSystems.newFileSystem(uri, Collections.emptyMap())) {
                        System.out.println("reopen " + Files.isDirectory(again.getPath("/")) + " " + Arrays.hashCode(bytes));
                    }
                    Files.delete(file);
                }
            }
        }
        Path existing = Paths.get("plain.zip");
        byte[] before = Files.readAllBytes(existing);
        try (FileSystem fs = FileSystems.newFileSystem(URI.create("jar:" + existing.toUri()),
                Collections.singletonMap("create", "true"))) {
            System.out.println("existing " + Files.size(fs.getPath("dir/hello world")));
        }
        if (!Arrays.equals(before, Files.readAllBytes(existing))) throw new AssertionError("replaced");
    }
}

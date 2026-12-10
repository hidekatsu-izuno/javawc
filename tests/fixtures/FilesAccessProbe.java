import java.io.IOException;
import java.nio.file.AccessMode;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.spi.FileSystemProvider;

public final class FilesAccessProbe {
    private static String modes(Path path) {
        return Files.isReadable(path) + "/" + Files.isWritable(path) + "/" + Files.isExecutable(path);
    }

    private static String existence(Path path) {
        return Files.exists(path) + "/" + Files.notExists(path) + "/"
            + Files.exists(path, LinkOption.NOFOLLOW_LINKS) + "/"
            + Files.notExists(path, LinkOption.NOFOLLOW_LINKS);
    }

    private static String check(FileSystemProvider provider, Path path, AccessMode... access) {
        try {
            provider.checkAccess(path, access);
            return "ok";
        } catch (IOException | RuntimeException failure) {
            return failure.getClass().getSimpleName();
        }
    }

    public static void main(String[] args) {
        if (args.length != 0) {
            Path escaping = Paths.get("escaping");
            System.out.println(modes(escaping) + "/" + existence(escaping));
            return;
        }
        Path readable = Paths.get("readable");
        Path readonly = Paths.get("readonly");
        Path absent = Paths.get("absent");
        Path broken = Paths.get("broken");
        FileSystemProvider provider = readable.getFileSystem().provider();
        System.out.println("modes=" + modes(readable) + "/" + modes(readonly)
            + "/" + modes(Paths.get("executable")) + "/" + modes(Paths.get("blocked"))
            + "/" + modes(Paths.get("directory")));
        System.out.println("existing=" + existence(readable) + "/" + existence(Paths.get("blocked")));
        System.out.println("missing=" + modes(absent) + "/" + existence(absent)
            + "/" + existence(readable.resolve("child")));
        System.out.println("links=" + existence(broken) + "/" + existence(Paths.get("link")));
        System.out.println("provider=" + check(provider, readable, AccessMode.READ, AccessMode.WRITE)
            + "/" + check(provider, readonly, AccessMode.READ, AccessMode.WRITE)
            + "/" + check(provider, absent) + "/" + check(provider, readable, (AccessMode) null));
        System.out.println("enum=" + AccessMode.values().length + "/"
            + (AccessMode.valueOf("EXECUTE") == AccessMode.EXECUTE));
    }
}

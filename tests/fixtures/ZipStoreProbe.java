import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;

public class ZipStoreProbe {
    public static void main(String[] args) throws Exception {
        Path archive = Paths.get("sample files.zip");
        try (FileSystem fs = FileSystems.newFileSystem(archive, (ClassLoader)null)) {
            Path path = fs.getPath("dir/hello world");
            System.out.println("real " + path.toRealPath() + " same " + Files.isSameFile(path, fs.getPath("/dir/./hello world")));
            System.out.println("hidden " + Files.isHidden(path));
            try { fs.getPath("/missing").toRealPath(); }
            catch (Exception e) { System.out.println(e.getClass().getSimpleName()); }
            FileStore store = Files.getFileStore(path);
            System.out.println("store " + store.name() + " " + store.type() + " " + (store.isReadOnly() == fs.isReadOnly()));
            for (String attr : new String[]{"basic","zip","posix","dos","owner"}) System.out.println(attr + " " + store.supportsFileAttributeView(attr));
            System.out.println("basic class " + store.supportsFileAttributeView(BasicFileAttributeView.class));
            System.out.println("posix class " + store.supportsFileAttributeView(PosixFileAttributeView.class));
            System.out.println("size " + (store.getTotalSpace() == Files.size(archive)) + " " + (store.getTotalSpace() == (Long)store.getAttribute("totalSpace")));
            for (FileStore current : fs.getFileStores()) System.out.println("listed " + current.type() + " " + current.name().equals(store.name()));
        }
    }
}

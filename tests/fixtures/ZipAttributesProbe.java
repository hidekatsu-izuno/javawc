import java.net.URI;
import java.nio.ByteBuffer;
import java.nio.channels.SeekableByteChannel;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;

public class ZipAttributesProbe {
    static void attributes(Path path) throws Exception {
        for (String query : new String[]{"zip:*", "basic:*", "zip:method,size,,crc,method,unknown",
                "zip:compressedSize,method,crc", "basic:method,size", "isDirectory,size", "zip:*,size"}) {
            Map<String, Object> values = Files.readAttributes(path, query);
            System.out.println(path + " " + query + " " + values.getClass().getSimpleName()
                + " " + values.keySet() + " " + values.get("size") + " " + values.get("method")
                + " " + values.get("crc") + " " + values.get("compressedSize"));
        }
    }

    public static void main(String[] args) throws Exception {
        URI modes = URI.create("jar:" + Paths.get("modes.zip").toUri());
        try (FileSystem fs = FileSystems.newFileSystem(modes, Collections.emptyMap())) {
            attributes(fs.getPath("/"));
            attributes(fs.getPath("/dir")); // No directory entry in the central directory.
            attributes(fs.getPath("/dir/file"));
            for (String dir : new String[]{"/", "/dir"}) {
                Path path = fs.getPath(dir);
                BasicFileAttributes attrs = Files.readAttributes(path, BasicFileAttributes.class);
                FileTime modified = attrs.lastModifiedTime();
                System.out.println("implicit " + dir + " " + (modified.toMillis() > 0 ? "present" : Long.toString(modified.toMillis()))
                    + " " + (attrs.creationTime() == null) + " " + (attrs.lastAccessTime() == null)
                    + " " + modified.equals(Files.getLastModifiedTime(fs.getPath("/")))
                    + " " + modified.equals(attrs.creationTime())
                    + " " + modified.equals(attrs.lastAccessTime())
                    + " " + Files.getAttribute(path, "zip:method").getClass().getName()
                    + " " + Files.getAttribute(path, "zip:crc").getClass().getName());
            }
        }
        URI mount = URI.create("jar:" + Paths.get("sample files.zip").toUri());
        try (FileSystem fs = FileSystems.newFileSystem(mount, Collections.emptyMap())) {
            Path p = fs.getPath("/dir/hello world");
            System.out.println("uri " + p.toUri().getScheme() + " " + p.toUri().getSchemeSpecificPart().endsWith("!/dir/hello world"));
            System.out.println("types " + Files.isDirectory(p.getRoot()) + " " + Files.isDirectory(p.getParent())
                    + " " + Files.isRegularFile(p) + " " + Files.isSymbolicLink(p));
            System.out.println("access " + Files.exists(p) + " " + Files.isReadable(p)
                    + " " + Files.notExists(fs.getPath("missing")));
            BasicFileAttributes attr = Files.readAttributes(p, BasicFileAttributes.class);
            System.out.println("size " + Files.size(p) + " " + attr.size() + " " + attr.fileKey());
            System.out.println("times " + (attr.lastModifiedTime().toMillis() > 0)
                    + " " + (attr.creationTime() != null) + " " + (attr.lastAccessTime() != null));
            BasicFileAttributeView view = Files.getFileAttributeView(p, BasicFileAttributeView.class);
            System.out.println("view " + view.name() + " " + view.readAttributes().size());
            attributes(p.getParent());
            for (String query : new String[]{"basic:*", "zip:*", "zip:size,method,crc", "isRegularFile,size", "zip:unknown"}) {
                Map<String, Object> attrs = Files.readAttributes(p, query);
                System.out.println(query + " " + new TreeSet<>(attrs.keySet()) + " " + attrs.get("method"));
            }
            for (String key : new String[]{"zip:crc", "zip:compressedSize", "zip:method"}) {
                Object value = Files.getAttribute(p, key);
                System.out.println(key + " " + value.getClass().getName() + " " + value);
            }
            try (SeekableByteChannel channel = Files.newByteChannel(p)) {
                ByteBuffer dst = ByteBuffer.allocate(1);
                long[] offsets = {6, 1, 8};
                try {
                    for (long pos : offsets) {
                        channel.position(pos);
                        System.out.println("seek " + channel.read(dst) + " " + dst.get(0) + " " + channel.position());
                        dst.clear();
                    }
                } catch (UnsupportedOperationException ex) {
                    // OpenJDK 8 cannot reposition. Compute the byte oracle from its
                    // sequential stream. The guest must still execute every seek.
                    if (!Boolean.getBoolean("probe.reference8")) throw ex;
                    byte[] data = Files.readAllBytes(p);
                    for (long pos : offsets) System.out.println("seek 1 " + data[(int)pos] + " " + (pos + 1));
                }
            }
        }
    }
}

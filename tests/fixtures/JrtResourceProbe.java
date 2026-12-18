import java.net.URI;
import java.nio.ByteBuffer;
import java.nio.channels.SeekableByteChannel;
import java.nio.file.*;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.*;

public class JrtResourceProbe {
    public static void main(String[] args) throws Exception {
        URI root = URI.create("jrt:/");
        FileSystem fs = FileSystems.getFileSystem(root);
        System.out.println(fs.provider().getScheme() + ":" + fs.isReadOnly() + ":" + fs.isOpen()
            + ":" + (fs == FileSystems.getFileSystem(root)));
        System.out.println(fs.supportedFileAttributeViews().contains("basic")
            + ":" + fs.supportedFileAttributeViews().contains("jrt"));
        for (Path p : fs.getRootDirectories()) System.out.println("root " + p);
        URI resource = String.class.getResource("String.class").toURI();
        Path path = Paths.get(resource);
        System.out.println(resource + " " + path + " " + path.toUri());
        System.out.println(Path.of(resource).equals(path) + ":" + (path.getFileSystem() == fs));
        System.out.println(fs.getPath("/modules", "java.base", "java/lang/String.class").equals(path));
        System.out.println(Files.exists(path) + ":" + Files.isDirectory(path.getParent()));
        BasicFileAttributes attrs = Files.readAttributes(path, BasicFileAttributes.class);
        byte[] data = Files.readAllBytes(path);
        System.out.println(attrs.isRegularFile() + ":" + (data.length > 4) + ":" + (data.length == attrs.size()));
        try (SeekableByteChannel ch = Files.newByteChannel(path)) {
            ByteBuffer b = ByteBuffer.allocate(4);
            try { ch.position(2); throw new AssertionError(); }
            catch (UnsupportedOperationException expected) { System.out.println("forward only"); }
            ch.read(b);
            System.out.println((data.length == ch.size()) + ":" + b.getInt(0));
        }
        Path link = fs.getPath("/packages/java.lang/java.base");
        System.out.println(Files.isSymbolicLink(link) + ":" + Files.readSymbolicLink(link)
            + ":" + Files.isSameFile(link, fs.getPath("/modules/java.base")));
        System.out.println(Files.exists(link.resolve("java/lang/String.class"))
            + ":" + Files.exists(fs.getPath("/packages/java.lang/no.such.module"))
            + ":" + Files.exists(fs.getPath("/modules/no.such.module/module-info.class")));
        for (Path child : new Path[]{path, link, link.getParent(), fs.getPath("/modules/java.base")}) {
            boolean found = false;
            try (DirectoryStream<Path> entries = Files.newDirectoryStream(child.getParent())) {
                for (Path entry : entries) if (entry.equals(child)) found = true;
            }
            System.out.println("listed " + child + " " + found);
        }
        System.out.println(Files.exists(path.resolveSibling("NotARealClass.class")));
        System.out.println(fs.getPath("/modules").toUri());
        System.out.println(fs.getPath("/modules/java.base/a b#c").toUri());
        for (String suffix : new String[]{"java.base?q=1", "java.base#x", "java.base/../foo", "/host/module"}) {
            try { Paths.get(URI.create("jrt:/" + suffix)); throw new AssertionError(); }
            catch (IllegalArgumentException rejected) { System.out.println("bad URI"); }
        }
        try { fs.close(); throw new AssertionError(); }
        catch (UnsupportedOperationException expected) { System.out.println("shared"); }
        try (FileSystem second = FileSystems.newFileSystem(root, Collections.emptyMap())) {
            System.out.println((second != fs) + ":" + second.isReadOnly());
        }
        System.out.println(fs.isOpen());
    }
}

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.file.*;
import java.util.Map;

public class UserAttributesProbe {
    static byte[] read(Path file, String name) throws IOException {
        return (byte[]) Files.getAttribute(file, "user:" + name);
    }
    public static void main(String[] args) throws Exception {
        Path file = Files.write(Paths.get("file"), new byte[0]);
        if (args.length != 0) {
            Path outside = Paths.get("outside");
            try {
                Files.setAttribute(outside, "user:outside", new byte[] {123});
                throw new AssertionError();
            } catch (AccessDeniedException expected) {
                System.out.println("outside denied");
            }
            return;
        }
        System.out.println(file.getFileSystem().supportedFileAttributeViews().contains("user"));
        System.out.println(Files.readAttributes(file, "user:*").isEmpty());
        byte[] data = new byte[]{0, 42, -1};
        System.out.println(Files.setAttribute(file, "user:test", data) == file);
        data[0] = 90;
        byte[] value = read(file, "test");
        System.out.println(value.length + "/" + value[0] + "/" + value[1] + "/" + value[2]);
        value[1] = 0;
        System.out.println(read(file, "test")[1]);
        file.getFileSystem().provider().setAttribute(file, "user:empty", new byte[0]);
        ByteBuffer source = ByteBuffer.wrap(new byte[]{1,2,3,4}, 1, 2).asReadOnlyBuffer();
        Files.setAttribute(file, "user:名前", source);
        System.out.println(source.position() + "/" + source.remaining());
        Map<String,Object> attributes = Files.readAttributes(file, "user:test,empty,名前");
        System.out.println(attributes.size() + "/" + ((byte[]) attributes.get("empty")).length);
        System.out.println(((byte[]) attributes.get("名前"))[1]);
        attributes.clear();
        System.out.println(Files.readAttributes(file, "user:*").size());
        ByteBuffer direct = ByteBuffer.allocateDirect(3);
        direct.put(new byte[]{10,20,30});
        direct.position(1);
        Files.setAttribute(file, "user:test", direct);
        System.out.println(direct.position() + "/" + read(file, "test")[0]);
        Path link = Files.createSymbolicLink(Paths.get("link"), file);
        System.out.println(read(link, "test")[1]);
        try {
            Files.setAttribute(link, "user:test", data, LinkOption.NOFOLLOW_LINKS);
            throw new AssertionError();
        } catch (IOException expected) {
            System.out.println("no follow");
        }
        System.out.println(read(file, "test")[1]);
        try {
            read(file, "absent");
            throw new AssertionError();
        } catch (FileSystemException expected) {
            System.out.println(expected.getFile());
        }
        try {
            Files.setAttribute(file, "user:bad", "string");
            throw new AssertionError();
        } catch (ClassCastException expected) {
            System.out.println("bad value");
        }
        try {
            Files.readAttributes(file, "user:");
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("bad name");
        }
    }
}

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.List;

public class UserViewProbe {
    public static void main(String[] args) throws Exception {
        Path path = Files.write(Paths.get("data"), new byte[0]);
        UserDefinedFileAttributeView view = Files.getFileAttributeView(path, UserDefinedFileAttributeView.class);
        System.out.println(view.name() + "/" + view.list().size());
        ByteBuffer source = ByteBuffer.wrap(new byte[] {0, 1, 2, 3, 4}, 1, 3).asReadOnlyBuffer();
        System.out.println(view.write("data", source) + "/" + source.position());
        System.out.println(view.size("data") + "/" + ((byte[]) Files.getAttribute(path, "user:data"))[2]);
        ByteBuffer target = ByteBuffer.allocateDirect(6);
        target.position(2);
        System.out.println(view.read("data", target) + "/" + target.position() + "/" + target.get(4));
        Files.setAttribute(path, "user:名前", new byte[] {4, 5});
        System.out.println(view.size("名前"));
        System.out.println(view.write("a,b", ByteBuffer.allocate(0)));
        System.out.println(view.read("a,b", ByteBuffer.allocate(0)));
        List<String> names = view.list();
        System.out.println(names.size() + "/" + names.contains("a,b") + "/" + names.contains("名前"));
        try {
            names.clear();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        ByteBuffer small = ByteBuffer.allocate(2);
        try {
            view.read("data", small);
            throw new AssertionError();
        } catch (FileSystemException expected) {
            System.out.println(expected.getMessage() + "/" + expected.getReason());
            System.out.println(expected.getFile() + "/" + small.position());
        }
        try {
            view.read("data", ByteBuffer.allocate(4).asReadOnlyBuffer());
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        view.delete("a,b");
        System.out.println(names.size() + "/" + view.list().size());
        try {
            view.delete("a,b");
            throw new AssertionError();
        } catch (FileSystemException expected) {
            System.out.println(expected.getMessage() + "/" + expected.getReason());
        }
        try {
            view.size("名前なし");
            throw new AssertionError();
        } catch (FileSystemException expected) {
            System.out.println(expected.getMessage() + "/" + expected.getReason());
        }
        try {
            view.read("a,b", small);
            throw new AssertionError();
        } catch (FileSystemException expected) {
            System.out.println(expected.getMessage() + "/" + expected.getReason() + "/" + small.position());
        }
        Path link = Files.createSymbolicLink(Paths.get("link"), path);
        UserDefinedFileAttributeView nofollow = path.getFileSystem().provider()
                .getFileAttributeView(link, UserDefinedFileAttributeView.class, LinkOption.NOFOLLOW_LINKS);
        try {
            nofollow.delete("data");
            throw new AssertionError();
        } catch (IOException expected) {
            System.out.println(view.size("data"));
        }
        view.delete("data");
        view.delete("名前");
        System.out.println(Files.readAttributes(path, "user:*").isEmpty());
    }
}

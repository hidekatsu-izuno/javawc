import java.nio.file.*;
import java.nio.file.attribute.*;
import java.nio.file.spi.FileSystemProvider;

public class ProviderOptionalProbe {
    static class Provider extends FileSystemsProbe.ExtraProvider {
        int mode;
        public <A extends BasicFileAttributes> A readAttributes(Path path, Class<A> type, LinkOption... options) {
            if (mode == 1) return FileTypeProviderProbe.fail(new NoSuchFileException("missing"));
            return FileTypeProviderProbe.fail(new AccessDeniedException("denied"));
        }
    }
    public static void main(String[] args) throws Exception {
        Path file = Files.write(Paths.get("file"), new byte[]{7, 8});
        FileSystemProvider provider = file.getFileSystem().provider();
        for (Path p : new Path[] {file, Paths.get("missing"), file.resolve("child")}) {
            for (LinkOption[] options : new LinkOption[][] { {}, {LinkOption.NOFOLLOW_LINKS} }) {
                try {
                    BasicFileAttributes attrs = provider.readAttributesIfExists(p, BasicFileAttributes.class, options);
                    System.out.println(attrs == null ? "missing" : attrs.size() + "/" + (attrs instanceof PosixFileAttributes));
                } catch (FileSystemException e) {
                    System.out.println(e.getReason());
                }
            }
        }
        System.out.println(provider.readAttributesIfExists(file, PosixFileAttributes.class).isRegularFile());
        Provider other = new Provider();
        other.mode = 1;
        System.out.println(other.readAttributesIfExists(file, BasicFileAttributes.class) == null);
        other.mode = 2;
        try {
            other.readAttributesIfExists(file, BasicFileAttributes.class);
            throw new AssertionError();
        } catch (AccessDeniedException e) {
            System.out.println(e.getFile());
        }
    }
}

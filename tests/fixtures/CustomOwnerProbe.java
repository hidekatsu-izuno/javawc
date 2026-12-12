import java.io.IOException;
import java.nio.file.*;
import java.nio.file.attribute.*;
import java.nio.file.spi.FileSystemProvider;

public class CustomOwnerProbe {
    static class Provider extends FileSystemsProbe.ExtraProvider implements FileOwnerAttributeView {
        UserPrincipal owner = () -> "initial";
        boolean supported = true;
        public String name() { return "owner"; }
        public UserPrincipal getOwner() { return owner; }
        public void setOwner(UserPrincipal value) { owner = value; }
        public <V extends FileAttributeView> V getFileAttributeView(
                Path path, Class<V> type, LinkOption... options) {
            if (type != FileOwnerAttributeView.class || !supported) return null;
            System.out.println(options.length);
            return type.cast(this);
        }
    }

    static class Source extends FilesLinesCloseProbe.Source {
        final Provider owners = new Provider();
        public FileSystemProvider provider() { return owners; }
    }

    static class Item extends FilesLinesCloseProbe.Item {
        final Source storage = new Source();
        public FileSystem getFileSystem() { return storage; }
    }

    public static void main(String[] args) throws IOException {
        Item item = new Item();
        System.out.println(Files.getOwner(item, LinkOption.NOFOLLOW_LINKS).getName());
        System.out.println(Files.setOwner(item, () -> "updated") == item);
        System.out.println(Files.getOwner(item).getName());
        item.storage.owners.supported = false;
        try {
            Files.getOwner(item);
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("missing view");
        }
    }
}

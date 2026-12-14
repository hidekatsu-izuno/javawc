import java.nio.file.FileStore;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.Iterator;

public class FileStoresProbe {
    public static void main(String[] args) throws Exception {
        Iterable<FileStore> stores = FileSystems.getDefault().getFileStores();
        if (args.length == 0) {
            if (stores.iterator().hasNext()) throw new AssertionError("unexpected host store");
            System.out.println("empty");
            return;
        }
        FileStore expected = Files.getFileStore(Paths.get(args[0]));
        int total = 0;
        int matches = 0;
        for (FileStore store : stores) {
            total++;
            if (expected.equals(store)) {
                matches++;
                System.out.println("same=" + (expected.hashCode() == store.hashCode())
                        + "/" + expected.name().equals(store.name())
                        + "/" + expected.type().equals(store.type())
                        + "/" + (expected.isReadOnly() == store.isReadOnly())
                        + "/" + (expected.getTotalSpace() == store.getTotalSpace()));
            }
        }
        if (matches != 1) throw new AssertionError("expected one match");
        if (args.length > 1 && total != matches) throw new AssertionError("non-guest store");
        Iterator<FileStore> other = stores.iterator();
        if (!other.hasNext()) throw new AssertionError("not repeatable");
        other.next();
        try {
            other.remove();
            throw new AssertionError("mutable");
        } catch (UnsupportedOperationException ok) {
            System.out.println("immutable");
        }
    }
}

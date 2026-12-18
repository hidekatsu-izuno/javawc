import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.*;
import static java.nio.file.attribute.AclEntryPermission.*;
import static java.nio.file.attribute.AclEntryFlag.*;

public class AclViewProbe {
    static class User implements UserPrincipal {
        int calls;
        public String getName() { return "alice"; }
        public int hashCode() { calls++; return 37; }
    }
    static class Source extends FilesLinesCloseProbe.Source {
        final View view = new View();
        public java.nio.file.spi.FileSystemProvider provider() { return view; }
    }
    static class Item extends FilesLinesCloseProbe.Item {
        final Source source = new Source();
        public FileSystem getFileSystem() { return source; }
    }
    static class View extends FileSystemsProbe.ExtraProvider implements AclFileAttributeView {
        public <V extends FileAttributeView> V getFileAttributeView(
                Path path, Class<V> type, LinkOption... options) {
            if (type != AclFileAttributeView.class) return null;
            if (options.length != 1 || options[0] != LinkOption.NOFOLLOW_LINKS)
                throw new AssertionError("missing option");
            return type.cast(this);
        }
        UserPrincipal owner;
        List<AclEntry> entries;
        public String name() { return "acl"; }
        public UserPrincipal getOwner() { return owner; }
        public void setOwner(UserPrincipal principal) { owner = principal; }
        public List<AclEntry> getAcl() { return new ArrayList<>(entries); }
        public void setAcl(List<AclEntry> acl) { entries = new ArrayList<>(acl); }
    }
    static void reject(Runnable action) {
        try {
            action.run();
            System.out.println("accepted");
        } catch (IllegalStateException ex) {
            System.out.println(ex.getMessage());
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }
    @SuppressWarnings({"rawtypes","unchecked"})
    public static void main(String[] args) throws Exception {
        Path path = Paths.get(".");
        System.out.println(Files.getFileAttributeView(path, AclFileAttributeView.class) == null);
        System.out.println(Files.getFileStore(path).supportsFileAttributeView(AclFileAttributeView.class));
        System.out.println(Files.getFileStore(path).supportsFileAttributeView("acl"));
        System.out.println(Arrays.toString(AclEntryType.values()));
        System.out.println(Arrays.toString(AclEntryPermission.values()));
        System.out.println(Arrays.toString(AclEntryFlag.values()));
        System.out.println((LIST_DIRECTORY == READ_DATA) + ":" + (ADD_FILE == WRITE_DATA)
                + ":" + (ADD_SUBDIRECTORY == APPEND_DATA));
        System.out.println(AclEntryPermission.class.getField("READ_DATA").isEnumConstant()
                + ":" + AclEntryPermission.class.getField("LIST_DIRECTORY").isEnumConstant());
        reject(() -> AclEntryPermission.valueOf("ADD_FILE"));
        User user = new User();
        AclEntry.Builder b = AclEntry.newBuilder();
        reject(() -> b.build());
        b.setType(AclEntryType.valueOf("ALLOW"));
        reject(() -> b.build());
        AclEntry empty = b.setPrincipal(user).build();
        System.out.println(empty + " " + empty.permissions().size() + ":" + empty.flags().size());
        Set<AclEntryPermission> perms = EnumSet.of(WRITE_DATA, READ_DATA);
        AclEntry first = b.setPermissions(perms).setFlags(INHERIT_ONLY, FILE_INHERIT, FILE_INHERIT).build();
        perms.clear();
        b.setPermissions(EXECUTE).setFlags(Collections.emptySet());
        System.out.println(first);
        System.out.println(b.build());
        first.permissions().clear();
        first.flags().add(DIRECTORY_INHERIT);
        System.out.println(first.permissions().contains(WRITE_DATA) + ":" + first.flags().size());
        int hash = first.hashCode();
        int calls = user.calls;
        System.out.println((first.hashCode() == hash) + ":" + (calls == user.calls || hash == 0));
        int legacy = first.type().hashCode();
        legacy = 127 * legacy + user.hashCode();
        legacy = 127 * legacy + first.permissions().hashCode();
        legacy = 127 * legacy + first.flags().hashCode();
        int modern = Objects.hash(first.type(), user, first.permissions(), first.flags());
        System.out.println((hash == legacy) + ":" + (hash == modern));
        AclEntry copy = AclEntry.newBuilder(first).build();
        System.out.println(first.equals(copy) + ":" + (first.hashCode() == copy.hashCode())
                + ":" + first.equals(null) + ":" + first.equals(b.build()));
        AclEntry all = AclEntry.newBuilder(first).setType(AclEntryType.DENY)
                .setFlags(EnumSet.allOf(AclEntryFlag.class)).setPermissions(AclEntryPermission.values()).build();
        Item item = new Item();
        AclFileAttributeView view = Files.getFileAttributeView(item,
                AclFileAttributeView.class, LinkOption.NOFOLLOW_LINKS);
        System.out.println(view == item.source.view);
        view.setOwner(user);
        view.setAcl(Arrays.asList(first, all));
        System.out.println(view.name() + ":" + (view.getOwner() == first.principal())
                + ":" + view.getAcl().get(0).type() + ":" + view.getAcl().get(1));
        reject(() -> AclEntry.newBuilder(null));
        reject(() -> b.setPrincipal(null));
        reject(() -> b.setType(null));
        reject(() -> b.setFlags((AclEntryFlag[]) null));
        reject(() -> b.setFlags((Set<AclEntryFlag>) null));
        reject(() -> b.setPermissions(READ_ACL, null));
        reject(() -> b.setPermissions((Set) EnumSet.of(FILE_INHERIT)));
        System.out.println(b.build());
    }
}

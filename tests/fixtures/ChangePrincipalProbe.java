import java.io.IOException;
import java.nio.file.*;
import java.nio.file.attribute.*;

public class ChangePrincipalProbe {
    public static void main(String[] args) throws Exception {
        UserPrincipalLookupService lookup = FileSystems.getDefault().getUserPrincipalLookupService();
        for (String key : new String[] {"gid", "uid"}) {
            boolean group = key.equals("gid");
            String attr = "unix:" + key;
            int id = Integer.parseInt(args[group ? 0 : 1]);
            for (boolean typed : new boolean[] {false, true}) {
                Path p = Files.createFile(Paths.get(key + typed));
                Object before = Files.getAttribute(p, attr);
                if (before.equals(id)) throw new AssertionError("Expected a different ID");
                PosixFileAttributeView view = Files.getFileAttributeView(p, PosixFileAttributeView.class);
                try {
                    if (!typed) Files.setAttribute(p, attr, id);
                    else if (group) view.setGroup(lookup.lookupPrincipalByGroupName(args[0]));
                    else view.setOwner(lookup.lookupPrincipalByName(args[1]));
                    PosixFileAttributes after = view.readAttributes();
                    if (!Files.getAttribute(p, attr).equals(id)
                            || (group ? after.group() : after.owner()).hashCode() != id)
                        throw new AssertionError("Wrong ID");
                    System.out.println(p + " changed");
                } catch (IOException ex) {
                    if (!Files.getAttribute(p, attr).equals(before)) throw new AssertionError(ex);
                    System.out.println(p + " " + ex.getClass().getSimpleName() + " " + ex.getMessage());
                }
            }
        }
    }
}

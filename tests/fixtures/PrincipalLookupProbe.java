import java.nio.file.FileSystems;
import java.nio.file.attribute.*;

public class PrincipalLookupProbe {
    private static final class Directory extends UserPrincipalLookupService {
        public UserPrincipal lookupPrincipalByName(String name) { return () -> "user-" + name; }
        public GroupPrincipal lookupPrincipalByGroupName(String name) { return () -> "group-" + name; }
    }

    public static void main(String[] args) throws Exception {
        UserPrincipalLookupService service = FileSystems.getDefault().getUserPrincipalLookupService();
        System.out.println(service == FileSystems.getDefault().getUserPrincipalLookupService());
        if (args.length != 0 && args[0].equals("isolated")) {
            try {
                service.lookupPrincipalByName("root");
                throw new AssertionError("unexpected lookup outside preopens");
            } catch (UserPrincipalNotFoundException expected) {
                System.out.println(service.lookupPrincipalByName("123").hashCode());
                return;
            }
        }
        UserPrincipalLookupService custom = new Directory();
        System.out.println(custom.lookupPrincipalByName("42").getName());
        System.out.println(custom.lookupPrincipalByGroupName("42").getName());
        System.out.println(java.nio.file.FileSystem.class
                .getMethod("getUserPrincipalLookupService").getReturnType() == UserPrincipalLookupService.class);
        UserPrincipal user = service.lookupPrincipalByName("root");
        GroupPrincipal group = service.lookupPrincipalByGroupName("root");
        System.out.println(user + "/" + user.getName() + "/" + user.hashCode());
        System.out.println(group + "/" + group.getName() + "/" + group.hashCode());
        System.out.println(user.equals(service.lookupPrincipalByName("000")));
        System.out.println(group.equals(service.lookupPrincipalByGroupName("0")));
        System.out.println(user.equals(group));
        System.out.println(group instanceof java.security.Principal);
        System.out.println(service.lookupPrincipalByName("１２３").hashCode());
        for (String name : new String[]{"OWNER@", "GROUP@", "EVERYONE@", "-1"}) {
            UserPrincipal value = service.lookupPrincipalByName(name);
            System.out.println(value.getName() + "/" + value.hashCode() + "/"
                    + (value == service.lookupPrincipalByName(name)) + "/"
                    + value.equals(service.lookupPrincipalByName("GROUP@")));
        }
        try {
            service.lookupPrincipalByGroupName("no-such-group-javawc");
            throw new AssertionError();
        } catch (java.io.IOException e) {
            if (args.length != 0 && args[0].equals("group-io")) {
                System.out.println("group I/O failure");
            } else {
                UserPrincipalNotFoundException missing = (UserPrincipalNotFoundException) e;
                System.out.println(missing.getName() + "/" + missing.getMessage());
            }
        }
        try {
            service.lookupPrincipalByName("2147483648");
            throw new AssertionError();
        } catch (UserPrincipalNotFoundException e) {
            System.out.println(e.getName());
        }
        try {
            service.lookupPrincipalByName(null);
        } catch (NullPointerException e) {
            System.out.println("null");
        }
        UserPrincipalNotFoundException error = new UserPrincipalNotFoundException("unknown");
        System.out.println(error.getName() + "/" + error.getMessage());
    }
}

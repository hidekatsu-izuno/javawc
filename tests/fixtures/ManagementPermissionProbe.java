import java.lang.management.ManagementPermission;
import java.security.PermissionCollection;
import java.security.BasicPermission;

public class ManagementPermissionProbe {
    public static void main(String[] args) {
        ManagementPermission control = new ManagementPermission("control");
        BasicPermission monitor = new ManagementPermission("monitor", "");
        System.out.println(control);
        System.out.println(monitor.getActions().length());
        System.out.println(control.implies(monitor));
        System.out.println(control.equals(new ManagementPermission("control", null)));
        System.out.println(control.equals(new RuntimePermission("control")));
        PermissionCollection group = monitor.newPermissionCollection();
        group.add(monitor);
        System.out.println(group.implies(new ManagementPermission("monitor")));
        System.out.println(group.implies(control));
        for (String name : new String[] {null, "", "*", "Monitor", "control", "monitor"}) {
            try {
                System.out.println(new ManagementPermission(name, "read"));
            } catch (RuntimeException ex) {
                System.out.println(ex.getClass().getName() + "/" + ex.getMessage());
            }
        }
    }
}

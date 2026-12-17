import java.security.PermissionCollection;
import java.util.Enumeration;
import java.security.Permission;
import javax.management.*;

public class JmxPermissionProbe {
    public static void main(String[] args) throws Exception {
        MBeanTrustPermission trust = new MBeanTrustPermission("*");
        System.out.println(trust.implies(new MBeanTrustPermission("register", "")));
        MBeanServerPermission create = new MBeanServerPermission(
                " newMBeanServer , createMBeanServer, findMBeanServer ");
        System.out.println(create.getName());
        System.out.println(create.hashCode());
        System.out.println(create.equals(new MBeanServerPermission("findMBeanServer,createMBeanServer")));
        System.out.println(create.implies(new MBeanServerPermission("newMBeanServer")));
        System.out.println(create.implies(new MBeanServerPermission("releaseMBeanServer")));
        PermissionCollection collection = create.newPermissionCollection();
        System.out.println(collection.elements().hasMoreElements());
        collection.add(create);
        collection.add(new MBeanServerPermission("releaseMBeanServer"));
        System.out.println(collection.implies(new MBeanServerPermission("*")));
        Enumeration<Permission> entries = collection.elements();
        System.out.println(entries.nextElement().getName());
        System.out.println(entries.hasMoreElements());
        collection.setReadOnly();
        try { collection.add(create); }
        catch (SecurityException expected) { System.out.println("read-only"); }

        MBeanPermission grant = new MBeanPermission("demo.*#Read[db:type=Pool,*]", "invoke, queryMBeans");
        MBeanPermission needed = new MBeanPermission("demo.Server", "Read",
                new ObjectName("db:type=Pool,name=A"), "queryNames");
        System.out.println(needed.getName());
        System.out.println(needed.hashCode());
        System.out.println(grant.getActions());
        System.out.println(grant.implies(needed));
        System.out.println(grant.implies(new MBeanPermission(null, null, null, "invoke")));
        System.out.println(grant.equals(new MBeanPermission(grant.getName(), "queryMBeans,invoke")));
        System.out.println(grant.implies(new MBeanPermission("demo.Server#Write[-]", "invoke")));
        System.out.println(grant.implies(new MBeanPermission("demo.Server#Read[other:type=Pool]", "invoke")));
        System.out.println(grant.implies(new MBeanPermission("demo.Server#Read[-]", "getAttribute")));
        System.out.println(new MBeanPermission("*", "*").implies(needed));
        try { new MBeanPermission("a[bad]", "invoke"); }
        catch (IllegalArgumentException expected) { System.out.println("bad name"); }
        try { new MBeanPermission("*", "unknown"); }
        catch (IllegalArgumentException expected) { System.out.println("bad action"); }
        try { new MBeanTrustPermission("*", "write"); }
        catch (IllegalArgumentException expected) { System.out.println("bad trust"); }
        try { new MBeanServerPermission("other"); }
        catch (IllegalArgumentException expected) { System.out.println("bad server"); }
    }
}

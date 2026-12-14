import java.util.NoSuchElementException;
import javax.naming.NamingEnumeration;
import javax.naming.directory.*;

public final class JndiDirectoryProbe {
    public static void main(String[] args) throws Exception {
        Attribute id = new BasicAttribute("Uid");
        System.out.println(id);
        try { id.get(); }
        catch (NoSuchElementException e) { System.out.println("empty"); }
        System.out.println(id.add("a") + " " + id.add("a"));
        id.add("c");
        id.add(1, "b");
        try { id.set(0, "a"); }
        catch (IllegalStateException e) { System.out.println("duplicate"); }
        System.out.println(id.set(2, "d"));
        System.out.println(id + " " + id.get() + " " + id.get(1));
        NamingEnumeration<?> values = id.getAll();
        while (values.hasMore()) System.out.println(values.next());
        values.close();
        Attribute copy = (Attribute) id.clone();
        System.out.println(copy.equals(id) + " " + (id.hashCode() == copy.hashCode()));
        System.out.println(copy.remove("b") + " " + copy.remove(0) + " " + copy.equals(id));
        copy.clear();
        System.out.println(copy.size() + " " + id.size());
        Attribute ordered = new BasicAttribute("keys", true);
        ordered.add("a");
        ordered.add("a");
        System.out.println(ordered.isOrdered() + " " + ordered);
        Attribute binary = new BasicAttribute("binary", new byte[]{1,2});
        System.out.println(binary.contains(new byte[]{1,2}) + " " + binary.hashCode());
        Attribute array = new BasicAttribute("array", new String[]{"a", "b"});
        System.out.println(array.contains(new Object[]{"a", "b"}) + " "
            + array.contains(new String[]{"a", "b"}));
        System.out.println(array.add(null) + " " + array.add(null));
        Object inner = new String[]{"x"};
        array.add(new Object[]{inner});
        System.out.println(array.contains(new Object[]{new String[]{"x"}}) + " "
            + array.contains(new Object[]{inner}));
        try { binary.getAttributeDefinition(); }
        catch (javax.naming.OperationNotSupportedException e) { System.out.println("schema"); }
        Attributes attrs = new BasicAttributes(true);
        System.out.println(attrs.put(id));
        System.out.println(attrs.isCaseIgnored() + " " + (attrs.get("uID") == id));
        System.out.println(attrs.getIDs().nextElement() + " " + attrs.getAll().next());
        System.out.println(attrs);
        Attributes clone = (Attributes) attrs.clone();
        System.out.println(clone.equals(attrs) + " " + (attrs.hashCode() == clone.hashCode()));
        System.out.println(clone.put("uid", "e") + " " + clone.remove("Uid"));
        System.out.println(clone + " " + attrs.size());
        ModificationItem change = new ModificationItem(DirContext.REPLACE_ATTRIBUTE, id);
        System.out.println(change + " " + change.getModificationOp());
        try { new ModificationItem(0, id); }
        catch (IllegalArgumentException e) { System.out.println("invalid"); }
        SearchControls ctrl = new SearchControls();
        System.out.println(ctrl.getSearchScope());
        ctrl = new SearchControls(SearchControls.SUBTREE_SCOPE, 9000000000L, 5,
                                  new String[]{"uid"}, true, false);
        ctrl.setTimeLimit(42);
        System.out.println(ctrl.getSearchScope() + " " + ctrl.getCountLimit() + " "
            + ctrl.getTimeLimit() + " " + ctrl.getReturningAttributes()[0] + " "
            + ctrl.getReturningObjFlag() + " " + ctrl.getDerefLinkFlag());
        SearchResult r = new SearchResult("user", "type", "alice", attrs, false);
        System.out.println(r);
        System.out.println(new SearchResult("relative", "alice", attrs));
        System.out.println(r.getName() + " " + r.getClassName() + " " + r.getObject()
            + " " + r.isRelative() + " " + (r.getAttributes() == attrs));
    }
}

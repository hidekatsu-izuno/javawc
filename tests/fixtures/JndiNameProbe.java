import javax.naming.CompositeName;
import javax.naming.CompoundName;
import javax.naming.InvalidNameException;
import javax.naming.Name;
import java.util.Enumeration;
import java.util.Properties;

public class JndiNameProbe {
    static class FromComponents extends CompositeName {
        FromComponents(Enumeration<String> parts) { super(parts); }
    }

    static class WithSyntax extends CompoundName {
        WithSyntax(Enumeration<String> parts, Properties syntax) { super(parts, syntax); }
        boolean uses(Properties syntax) { return mySyntax == syntax; }
    }

    static void show(Name name) throws Exception {
        System.out.println(name + " [" + name.size() + "] " + name.hashCode() + " " + name.isEmpty());
        for (Enumeration<String> it = name.getAll(); it.hasMoreElements();) {
            System.out.println("<" + it.nextElement() + ">");
        }
        Name copy = (Name) name.clone();
        System.out.println(name.equals(copy) + " " + name.compareTo(copy));
        if (name.size() > 1) {
            Name first = name.getPrefix(1);
            Name rest = name.getSuffix(1);
            System.out.println(first + " " + rest + " " + name.startsWith(first) + " " + name.endsWith(rest));
            System.out.println(copy.remove(0) + " " + copy.get(0) + " " + copy.addAll(0, first).equals(name));
            System.out.println(first.addAll(rest).equals(name));
        }
    }

    public static void main(String[] args) throws Exception {
        for (String s : new String[]{"", "/", "//", "a//b/", "a\\/b/c", "'a/b'/\"x\"/z", "x\\\\", "日本/語"}) {
            show(new CompositeName(s));
        }
        CompositeName n = new CompositeName();
        n.add("b").add(0, "a").add("c/d");
        show(new FromComponents(n.getAll()));
        System.out.println(n.compareTo(new CompositeName("c")));
        try { new CompositeName("'unclosed"); }
        catch (InvalidNameException ex) { System.out.println("bad quote"); }
        try { new CompositeName("dangling\\"); }
        catch (InvalidNameException ex) { System.out.println("bad escape"); }
        try { n.getPrefix(-1); }
        catch (IndexOutOfBoundsException ex) { System.out.println("bad prefix"); }

        Properties p = new Properties();
        p.setProperty("jndi.syntax.direction", "right_to_left");
        p.setProperty("jndi.syntax.separator", ".");
        p.setProperty("jndi.syntax.separator2", "/");
        p.setProperty("jndi.syntax.escape", "\\");
        p.setProperty("jndi.syntax.ignorecase", "true");
        p.setProperty("jndi.syntax.trimblanks", "true");
        CompoundName a = new CompoundName("Foo. Bar /EXAMPLE", p);
        show(a);
        System.out.println(a.equals(new CompoundName("foo.bar.example", p)));
        WithSyntax b = new WithSyntax(a.getAll(), p);
        System.out.println(b.uses(p) + " " + b);
        show(new CompoundName("a\\.b.c", p));
        try { new CompoundName("x", new Properties()).add("y"); }
        catch (InvalidNameException ex) { System.out.println("flat"); }
        try { a.addAll(n); }
        catch (InvalidNameException ex) { System.out.println("mixed"); }
        try { a.compareTo(n); }
        catch (ClassCastException ex) { System.out.println("compare"); }
    }
}

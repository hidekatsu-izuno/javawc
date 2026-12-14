import javax.naming.CompositeName;
import javax.naming.CompoundName;
import javax.naming.LinkRef;
import javax.naming.MalformedLinkException;
import javax.naming.Name;
import javax.naming.StringRefAddr;
import javax.naming.spi.ResolveResult;
import java.util.Properties;

public class JndiResolutionProbe {
    static class State extends ResolveResult {
        void show() { System.out.println(resolvedObj + " " + remainingName); }
    }

    static void show(ResolveResult result) {
        System.out.println(result.getResolvedObj() + " " + result.getRemainingName());
    }

    public static void main(String[] args) throws Exception {
        State s = new State();
        s.show();
        s.setResolvedObj("ctx");
        Name name = new CompositeName("one/two");
        s.setRemainingName(name);
        name.add("changed");
        s.show();
        s.getRemainingName().add("visible");
        s.appendRemainingComponent("x/y");
        s.appendRemainingName(new CompositeName("three/four"));
        s.appendRemainingName(null);
        s.appendRemainingComponent(null);
        s.show();
        s.setRemainingName(null);
        s.appendRemainingName(name);
        name.remove(0);
        s.show();
        s.appendRemainingName(new CompoundName("ignored", new Properties()));
        s.show();
        show(new ResolveResult("string", "a/b"));
        show(new ResolveResult("invalid", "'bad"));
        show(new ResolveResult("name", name));
        show(new ResolveResult("none", (Name) null));
        LinkRef link = new LinkRef(name);
        name.add("later");
        System.out.println(link.getClassName() + " " + link.getLinkName() + " " + link.size());
        System.out.println(link.get(0).getType() + " " + link.get(0).getContent());
        link.clear();
        try { link.getLinkName(); }
        catch (MalformedLinkException ex) { System.out.println("bad link"); }
        link.add(new StringRefAddr("LinkAddress", "other"));
        System.out.println(link.getLinkName());
        System.out.println(new LinkRef("raw/name").getLinkName());
        Properties syntax = new Properties();
        syntax.setProperty("jndi.syntax.direction", "left_to_right");
        syntax.setProperty("jndi.syntax.separator", ",");
        syntax.setProperty("jndi.syntax.separator.typeval", "=");
        syntax.setProperty("jndi.syntax.beginquote", "\"");
        syntax.setProperty("jndi.syntax.escape", "\\");
        Name attributes = new CompoundName("cn=\"a,b\",dc=net", syntax);
        System.out.println(attributes.size() + " " + attributes.get(0) + " " + attributes);
        syntax.setProperty("jndi.syntax.direction", "BAD");
        try { new CompoundName("bad", syntax); }
        catch (IllegalArgumentException ex) { System.out.println("bad direction"); }
    }
}

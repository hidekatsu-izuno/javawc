import java.util.Hashtable;
import java.util.HashMap;
import javax.naming.*;
import javax.naming.spi.*;
import javax.naming.ldap.*;

public class JndiProviderProbe {
    public static class Factory implements InitialContextFactory {
        public Context getInitialContext(Hashtable<?,?> env) throws NamingException {
            return new Local(env);
        }
    }
    static class Local extends InitialContext {
        private final HashMap<String,Object> values = new HashMap<>();
        Local(Hashtable<?,?> env) throws NamingException {
            super(true);
            values.put("key", env.get("key"));
        }
        public void bind(String name, Object value) throws NamingException {
            if (values.containsKey(name)) throw new NameAlreadyBoundException(name);
            values.put(name, value);
        }
        public Object lookup(String name) throws NamingException {
            if (!values.containsKey(name)) throw new NameNotFoundException(name);
            return values.get(name);
        }
        public void close() { values.clear(); }
    }
    public static void main(String[] args) throws Exception {
        try { new InitialContext().lookup("key"); throw new AssertionError(); }
        catch (NoInitialContextException e) { System.out.println("missing provider"); }
        Hashtable<String,Object> props = new Hashtable<>();
        props.put(Context.INITIAL_CONTEXT_FACTORY, Factory.class.getName());
        props.put("key", "original");
        Context ctx = new InitialContext(props);
        props.put("key", "changed");
        System.out.println(ctx.lookup("key"));
        ctx.bind("second", "added");
        System.out.println(ctx.lookup("second"));
        try { ctx.bind("second", "again"); throw new AssertionError(); }
        catch (NameAlreadyBoundException ex) { System.out.println(ex.getExplanation()); }
        try { ctx.lookup("absent"); throw new AssertionError(); }
        catch (NameNotFoundException ex) { System.out.println(ex.getMessage()); }
        ctx.close();
        Context other = NamingManager.getInitialContext(props);
        System.out.println(other.lookup("key"));
        other.close();
        CannotProceedException ex = new CannotProceedException("partial");
        Name n = new CompositeName("a/b");
        ex.setRemainingNewName(n);
        ex.setAltName(n);
        n.add("c");
        System.out.println(ex.getRemainingNewName() + " " + ex.getAltName());
        Control control = new BasicControl("1.2.3", true, new byte[]{42});
        System.out.println(control.getID() + " " + control.isCritical() + " " + control.getEncodedValue()[0]);
        Control referral = new ManageReferralControl();
        System.out.println(referral.getID() + " " + referral.isCritical());
    }
}

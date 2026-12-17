import java.util.Hashtable;
import javax.naming.*;
import javax.naming.directory.*;
import javax.naming.ldap.*;
import javax.naming.spi.*;

public class JndiDirectoryManagerProbe {
    public static class Provider extends ControlFactory implements DirObjectFactory, DirStateFactory {
        public Object getObjectInstance(Object obj, Name name, Context ctx, Hashtable<?,?> env) {
            return "regular";
        }
        public Object getObjectInstance(Object obj, Name name, Context ctx, Hashtable<?,?> env, Attributes a) {
            return a.get("key") == null ? "missing" : "directory";
        }
        public Object getStateToBind(Object obj, Name name, Context ctx, Hashtable<?,?> env) {
            return "regular";
        }
        public Result getStateToBind(Object obj, Name name, Context ctx, Hashtable<?,?> env, Attributes a) {
            return new Result("bound", a);
        }
        public Control getControlInstance(Control ctl) {
            return new BasicControl("converted");
        }
    }

    public static void main(String[] args) throws Exception {
        Hashtable<String, Object> env = new Hashtable<>();
        env.put(Context.OBJECT_FACTORIES, Provider.class.getName());
        env.put(Context.STATE_FACTORIES, Provider.class.getName());
        env.put(LdapContext.CONTROL_FACTORIES, Provider.class.getName());
        Attributes a = new BasicAttributes("key", "value");
        System.out.println(DirectoryManager.getObjectInstance("original", null, null, env, a));
        DirStateFactory.Result state = DirectoryManager.getStateToBind("original", null, null, env, a);
        System.out.println(state.getObject());
        System.out.println(state.getAttributes() == a);
        System.out.println(DirectoryManager.getStateToBind("original", null, null, null, a).getObject());
        Control ctl = new BasicControl("plain");
        System.out.println(ControlFactory.getControlInstance(ctl, null, env).getID());
        System.out.println(ControlFactory.getControlInstance(ctl, null, null) == ctl);
        System.out.println(NamingManager.getURLContext("absent", null) == null);
        System.out.println(NamingManager.hasInitialContextFactoryBuilder());
        NamingManager.setInitialContextFactoryBuilder(e -> ignored -> null);
        System.out.println(NamingManager.hasInitialContextFactoryBuilder());
        System.out.println(NamingManager.getInitialContext(env) == null);
        try { NamingManager.setInitialContextFactoryBuilder(null); }
        catch (IllegalStateException expected) { System.out.println("already installed"); }
        NamingManager.setObjectFactoryBuilder((obj, e) -> new Provider());
        System.out.println(NamingManager.getObjectInstance("input", null, null, null));
    }
}

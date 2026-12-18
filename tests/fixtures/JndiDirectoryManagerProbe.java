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

    public static class InitialFactory implements InitialContextFactory {
        private int calls;
        public Context getInitialContext(Hashtable<?,?> env) {
            System.out.println(++calls + " " + env.get("marker"));
            return (Context) env.get("context");
        }
    }

    public static class ContinuationFactory implements ObjectFactory {
        public Object getObjectInstance(Object obj, Name name, Context ctx, Hashtable<?,?> env) {
            CannotProceedException cpe = (CannotProceedException) env.get(NamingManager.CPE);
            System.out.println(cpe.getResolvedObj() == obj);
            System.out.println(env.get("marker"));
            return ctx;
        }
    }

    private static void continuation(Context initial) throws NamingException {
        CannotProceedException cpe = new CannotProceedException();
        Hashtable<String, Object> original = new Hashtable<>();
        original.put(Context.OBJECT_FACTORIES, ContinuationFactory.class.getName());
        original.put("marker", "retained");
        cpe.setEnvironment(original);
        cpe.setAltNameCtx(initial);
        try { NamingManager.getContinuationContext(cpe); }
        catch (CannotProceedException expected) { System.out.println(expected == cpe); }
        cpe.setResolvedObj(initial);
        System.out.println(NamingManager.getContinuationContext(cpe) == initial);
        cpe.setResolvedObj("continue");
        System.out.println(NamingManager.getContinuationContext(cpe) == initial);
        System.out.println(original.containsKey(NamingManager.CPE));
        cpe.setEnvironment(null);
        cpe.setResolvedObj(new Reference("target", ContinuationFactory.class.getName(), null));
        System.out.println(NamingManager.getContinuationContext(cpe) == initial);
    }

    public static void main(String[] args) throws Exception {
        Hashtable<String, Object> env = new Hashtable<>();
        env.put(Context.OBJECT_FACTORIES, Provider.class.getName());
        env.put(Context.STATE_FACTORIES, Provider.class.getName());
        env.put(LdapContext.CONTROL_FACTORIES, Provider.class.getName());
        Attributes a = new BasicAttributes("key", "value");
        System.out.println(DirectoryManager.getObjectInstance("original", null, null, env, a));
        DirStateFactory.Result state = DirectoryManager.getStateToBind("original", null, null, env, a);
        System.out.println(NamingManager.getStateToBind("original", null, null, env));
        System.out.println(state.getObject());
        System.out.println(state.getAttributes() == a);
        System.out.println(DirectoryManager.getStateToBind("original", null, null, null, a).getObject());
        Control ctl = new BasicControl("plain");
        System.out.println(ControlFactory.getControlInstance(ctl, null, env).getID());
        System.out.println(ControlFactory.getControlInstance(ctl, null, null) == ctl);
        System.out.println(NamingManager.getURLContext("absent", null) == null);
        env.put(Context.URL_PKG_PREFIXES, "unavailable:deployment");
        System.out.println(NamingManager.getURLContext("demo", env).lookup("key"));
        Context initial = new InitialContext(env);
        env.put("caller", initial);
        Name name = new CompositeName("relative");
        Reference urls = new Reference("app.Resource");
        urls.add(new StringRefAddr("other", "demo:wrong"));
        urls.add(new StringRefAddr("URL", "folder/demo:wrong"));
        urls.add(new StringRefAddr("URL", "missing:x"));
        urls.add(new StringRefAddr("URL", "demo:skip"));
        System.out.println(NamingManager.getObjectInstance(urls, name, initial, env));
        System.out.println(DirectoryManager.getObjectInstance(urls, name, initial, env, a));
        urls.add(new StringRefAddr("uRl", "demo:found"));
        urls.add(new StringRefAddr("URL", "demo:later"));
        Referenceable indirect = () -> urls;
        System.out.println(NamingManager.getObjectInstance(indirect, name, initial, env));
        System.out.println(DirectoryManager.getObjectInstance(indirect, name, initial, env, a));
        env.remove("caller");
        continuation(initial);
        Hashtable<String, Object> config = new Hashtable<>();
        config.put(Context.INITIAL_CONTEXT_FACTORY, InitialFactory.class.getName());
        config.put("context", initial);
        config.put("marker", "first");
        System.out.println(NamingManager.getInitialContext(config) == initial);
        Hashtable<String, Object> next = new Hashtable<>();
        next.put(Context.INITIAL_CONTEXT_FACTORY, InitialFactory.class.getName());
        next.put("marker", "second");
        System.out.println(NamingManager.getInitialContext(next) == null);
        System.out.println(initial.lookup("demo:key/value"));
        System.out.println(initial.lookup(new CompositeName("demo:key/value")));
        try { initial.lookup("folder/demo:key"); }
        catch (NoInitialContextException expected) { System.out.println("default"); }
        env.put("invalid", "true");
        System.out.println(NamingManager.getURLContext("demo", env) == null);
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

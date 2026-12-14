import java.util.Hashtable;
import javax.naming.*;
import javax.naming.spi.*;

public class JndiFactoryProbe {
    public static class Skip implements ObjectFactory, StateFactory {
        public Object getObjectInstance(Object input, Name name, Context ctx, Hashtable<?,?> env) {
            return null;
        }
        public Object getStateToBind(Object input, Name name, Context ctx, Hashtable<?,?> env) {
            return null;
        }
    }
    public static class Convert implements ObjectFactory, StateFactory {
        public Object getObjectInstance(Object input, Name name, Context ctx, Hashtable<?,?> env) {
            return input instanceof Reference ? ((Reference)input).getClassName() : "value=" + input;
        }
        public Object getStateToBind(Object input, Name name, Context ctx, Hashtable<?,?> env) {
            return "state=" + input;
        }
    }
    public static void main(String[] args) throws Exception {
        Hashtable<String,String> props = new Hashtable<>();
        String factories = Skip.class.getName() + ":" + Convert.class.getName();
        props.put(Context.OBJECT_FACTORIES, factories);
        props.put(Context.STATE_FACTORIES, factories);
        Reference ref = new Reference("app.Resource", Convert.class.getName(), null);
        Referenceable indirect = () -> ref;
        System.out.println(NamingManager.getObjectInstance(indirect, null, null, props));
        System.out.println(NamingManager.getObjectInstance("direct", null, null, props));
        System.out.println(NamingManager.getStateToBind("bound", null, null, props));
        System.out.println(NamingManager.getObjectInstance("original", null, null, null));
        NamingException ex = new NamingException("partial");
        ex.appendRemainingComponent("a/b");
        ex.appendRemainingName(new CompositeName("c/d"));
        System.out.println(ex.getRemainingName().size() + " " + ex.getRemainingName().get(0));
    }
}

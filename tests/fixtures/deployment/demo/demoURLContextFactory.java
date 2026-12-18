package deployment.demo;

import java.util.Hashtable;
import javax.naming.*;
import javax.naming.spi.ObjectFactory;

public class demoURLContextFactory implements ObjectFactory {
    public Object getObjectInstance(Object obj, Name name, Context ctx, Hashtable<?,?> env)
            throws NamingException {
        if (obj != null) {
            if ("demo:skip".equals(obj)) return null;
            return obj + "-" + name.get(0) + "-" + (ctx == env.get("caller"));
        }
        if (name != null || ctx != null) throw new AssertionError();
        return env.get("invalid") == null ? new Local() : "not a context";
    }

    static class Local extends InitialContext {
        Local() throws NamingException { super(true); }
        public Object lookup(Name name) { return "components-" + name.size(); }
        public Object lookup(String name) { return "demo-" + name; }
    }
}

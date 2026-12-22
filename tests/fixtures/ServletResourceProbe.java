package probe;

import jakarta.annotation.PostConstruct;
import jakarta.annotation.Resource;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.util.Hashtable;
import java.util.HashSet;
import javax.naming.Binding;
import javax.naming.CompositeName;
import javax.naming.Context;
import javax.naming.InitialContext;
import javax.naming.NameClassPair;
import javax.naming.NamingEnumeration;
import javax.naming.NameNotFoundException;
import javax.naming.NamingException;
import javax.naming.NotContextException;
import javax.naming.OperationNotSupportedException;
import javax.naming.spi.InitialContextFactory;

class ResourceBase extends HttpServlet {
    @Resource(name="title") protected String title;
}

@WebServlet("/*")
public class ServletResourceProbe extends ResourceBase {
    public static class Factory implements InitialContextFactory {
        public Context getInitialContext(Hashtable<?, ?> env) throws NamingException {
            return new Local();
        }
    }
    private static class Local extends InitialContext {
        Local() throws NamingException { super(true); }
        @Override public Object lookup(String name) { return "local:" + name; }
        @Override public void close() {}
    }
    public enum Mode { LIGHT, DARK }
    private static boolean initialized;
    public enum Lazy {
        VALUE;
        static { initialized = true; }
    }
    @Resource private int limit;
    @Resource(name="enabled") private Boolean enabled;
    @Resource(name="mark") private char mark;
    @Resource(name="count") private long count;
    private String suffix;
    private int calls;
    private String result;
    private Mode mode;
    private Class<?> kind;
    private String alias;

    private void setAlias(String value) {
        alias = "setter:" + value;
    }

    @Resource(name="suffix")
    private void setSuffix(String value) {
        suffix = value;
        calls++;
    }

    @PostConstruct private void ready() {
        result = title + "/" + limit + "/" + enabled + "/" + mark + "/" + count
            + "/" + suffix + "/" + calls;
        if (mode != null) result += "/" + mode.name() + "/" + kind.getName() + "/" + alias;
    }

    private void checkListing(InitialContext initial, Context env) throws NamingException {
        if (mode != null) {
            boolean before = initialized;
            NamingEnumeration<Binding> deferred = env.listBindings("deferred");
            if (!deferred.hasMore() || initialized != before)
                throw new AssertionError("eager binding");
            deferred.close();
            if (initialized != before) throw new AssertionError("close initialized value");
            deferred = env.listBindings("deferred");
            Binding entry = deferred.next();
            if (!initialized || entry.getObject() != Lazy.VALUE)
                throw new AssertionError("unresolved binding");
            deferred.close();
            try {
                env.list("title");
                throw new AssertionError("listed a leaf");
            } catch (NotContextException expected) {}
        }
        NamingEnumeration<NameClassPair> names = initial.list("java:comp/env");
        HashSet<String> seen = new HashSet<>();
        while (names.hasMore()) {
            NameClassPair pair = names.next();
            if (!pair.isRelative() || !seen.add(pair.getName()) || pair.getName().contains("/"))
                throw new AssertionError("unexpected name " + pair.getName());
            if (pair.getName().equals("count") && !"java.lang.Long".equals(pair.getClassName()))
                throw new AssertionError("wrong entry class");
        }
        names.close();
        if (!seen.contains("probe.ServletResourceProbe") || !seen.contains("count"))
            throw new AssertionError("missing directory or leaf");
        NamingEnumeration<Binding> objects = env.listBindings(new CompositeName(""));
        while (objects.hasMoreElements()) {
            Binding b = objects.nextElement();
            if (!seen.remove(b.getName()) || !b.isRelative())
                throw new AssertionError("unexpected binding " + b.getName());
            if (b.getName().equals("probe.ServletResourceProbe") || b.getName().equals("deferred")) {
                if (!(b.getObject() instanceof Context)) throw new AssertionError("not a context");
            } else if (!env.lookup(b.getName()).equals(b.getObject())) {
                throw new AssertionError("wrong binding value");
            }
        }
        objects.close();
        if (!seen.isEmpty()) throw new AssertionError("missing bindings");
        NamingEnumeration<Binding> values = initial.listBindings("java:comp/env/probe.ServletResourceProbe");
        Binding value = values.next();
        if (!"limit".equals(value.getName()) || !Integer.valueOf(limit).equals(value.getObject())
                || values.hasMore()) throw new AssertionError("nested listing");
        values.close();
        names = env.list(new CompositeName("probe.ServletResourceProbe"));
        if (!"limit".equals(names.next().getName()) || names.hasMore())
            throw new AssertionError("nested name");
        names.close();
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        try {
            InitialContext initial = new InitialContext();
            Context env = (Context) initial.lookup("java:comp/env");
            Context nested = (Context) env.lookup("probe.ServletResourceProbe");
            checkListing(initial, env);
            String key = req.getParameter("key");
            if (key == null) key = "title";
            if (mode != null) {
                Hashtable<String, String> config = new Hashtable<>();
                config.put(Context.INITIAL_CONTEXT_FACTORY, Factory.class.getName());
                InitialContext explicit = new InitialContext(config);
                if (!"local:java:comp/env/title".equals(explicit.lookup("java:comp/env/title")))
                    throw new AssertionError("explicit factory was ignored");
                explicit.close();
                if (env.lookup("theme") != mode || env.lookup("kind") != kind)
                    throw new AssertionError("enum or class identity");
            }
            if (!title.equals(env.lookup(key))
                    || !Long.valueOf(count).equals(InitialContext.doLookup("java:comp/env/count"))
                    || !Integer.valueOf(limit).equals(nested.lookup("limit"))
                    || !enabled.equals(initial.lookup(new CompositeName("java:comp/env/enabled")))
                    || !Character.valueOf(mark).equals(env.lookupLink("mark")))
                throw new AssertionError("environment values differ");
            try {
                env.lookup("no-such-entry");
                throw new AssertionError("missing name was resolved");
            } catch (NameNotFoundException expected) {
                // A missing binding must not escape the application namespace.
            }
            for (Context context : new Context[] {nested, env}) {
                try {
                    context.close();
                } catch (OperationNotSupportedException readOnly) {
                    // Tomcat rejects close on read-only naming contexts.
                }
            }
            initial.close();
        } catch (NamingException ex) {
            throw new IOException(ex);
        }
        res.getWriter().print(result);
    }
}

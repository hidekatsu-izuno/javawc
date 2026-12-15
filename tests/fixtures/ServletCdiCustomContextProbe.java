package probe;

import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.RequestScoped;
import jakarta.enterprise.context.spi.AlterableContext;
import jakarta.enterprise.context.spi.Contextual;
import jakarta.enterprise.context.spi.CreationalContext;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/")
public class ServletCdiCustomContextProbe extends HttpServlet {
    static final class Value {
        final Key key;
        final int id;
        final CreationalContext<Value> owner;
        boolean closed;

        Value(Key key, CreationalContext<Value> owner) {
            this.key = key;
            this.owner = owner;
            id = ++created;
        }
    }

    static class Key implements Contextual<Value> {
        boolean returnNull, fail;
        AlterableContext duringDestroy;

        @Override public Value create(CreationalContext<Value> owner) {
            if (fail) throw new IllegalStateException("factory failed");
            return returnNull ? null : new Value(this, owner);
        }

        @Override public void destroy(Value value, CreationalContext<Value> owner) {
            if (value.key != this || value.owner != owner || value.closed)
                throw new AssertionError("wrong contextual instance or owner");
            if (duringDestroy != null && duringDestroy.get(this) != null)
                throw new AssertionError("instance still visible during destruction");
            value.closed = true;
            ++destroyed;
            owner.release();
        }
    }

    static final class StableKey extends Key implements jakarta.enterprise.inject.spi.PassivationCapable {
        @Override public String getId() { return "stable-key"; }
    }

    static final class EqualKey extends Key {
        @Override public int hashCode() { return 12; }
        @Override public boolean equals(Object other) { return other instanceof EqualKey; }
    }

    private static int created, destroyed;
    private static final Key shared = new EqualKey();
    private static final Key transientKey = new Key();
    private static Value lastRequest;
    @Inject BeanManager manager;

    private Value create(AlterableContext context, Key key) {
        if (context.get(key) != null || context.get(key, null) != null)
            throw new AssertionError("unexpected instance");
        var owner = manager.createCreationalContext(key);
        var value = context.get(key, owner);
        if (value == null || value.owner != owner || context.get(key) != value
                || context.get(key, null) != value
                || context.get(key, manager.createCreationalContext(key)) != value)
            throw new AssertionError("creation or reuse");
        return value;
    }

    public String result() {
        var app = (AlterableContext) manager.getContext(ApplicationScoped.class);
        var request = (AlterableContext) manager.getContext(RequestScoped.class);
        try {
            app.get(null);
            throw new AssertionError("null contextual");
        } catch (IllegalArgumentException expected) {}
        if (lastRequest != null && !lastRequest.closed)
            throw new AssertionError("request not destroyed");
        var persistent = lastRequest == null ? create(app, shared) : app.get(shared);
        if (persistent.closed) throw new AssertionError("application instance destroyed");

        transientKey.fail = true;
        try {
            app.get(transientKey, manager.createCreationalContext(transientKey));
            throw new AssertionError("creation failure swallowed");
        } catch (IllegalStateException expected) {}
        transientKey.fail = false;
        transientKey.returnNull = true;
        if (app.get(transientKey, manager.createCreationalContext(transientKey)) != null)
            throw new AssertionError("null result");
        transientKey.returnNull = false;
        var temporary = create(app, transientKey);
        var otherKey = new StableKey();
        var other = create(app, otherKey);
        if (app.get(new StableKey()) != other || app.get(new EqualKey()) != persistent)
            throw new AssertionError("contextual key equality");
        transientKey.duringDestroy = app;
        app.destroy(transientKey);
        app.destroy(transientKey);
        if (app.get(otherKey) != other) throw new AssertionError("lost next entry");
        app.destroy(otherKey);
        if (!temporary.closed || app.get(transientKey) != null || app.get(shared) != persistent)
            throw new AssertionError("explicit destruction");

        lastRequest = create(request, shared);
        if (app.get(shared) != persistent || persistent == lastRequest)
            throw new AssertionError("scope isolation");
        return persistent.id + "/" + temporary.id + "/" + lastRequest.id + "/" + destroyed;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}

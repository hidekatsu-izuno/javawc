package probe;

import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.NormalScope;
import jakarta.enterprise.context.spi.Context;
import jakarta.enterprise.context.spi.Contextual;
import jakarta.enterprise.context.spi.CreationalContext;
import jakarta.enterprise.event.Observes;
import jakarta.enterprise.inject.spi.AfterBeanDiscovery;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.enterprise.inject.spi.Extension;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InvalidObjectException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;
import java.lang.annotation.Annotation;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;

@Dependent
@WebServlet("/")
public class ServletCdiExtensionSerializationProbe extends HttpServlet {
    @NormalScope(passivating = true) @Retention(RetentionPolicy.RUNTIME)
    public @interface StoredScope {}

    @NormalScope @Retention(RetentionPolicy.RUNTIME)
    public @interface LiveScope {}

    @LiveScope
    public static class Service {
        int calls;
        public int next() { return ++calls; }
    }

    @ApplicationScoped
    public static class Shared {
        int calls;
        public int next() { return ++calls; }
    }

    @StoredScope
    public static class Item implements Serializable {
        private static final long serialVersionUID = 1L;
        @Inject Service service;
        @Inject Shared shared;
        Service alias;
        transient Object scratch;
        int sequence;

        public void prepare() {
            alias = service;
            scratch = new Object();
            sequence++;
        }
    }

    // Each context holds the actual target for one bean.
    public static class TestContext implements Context {
        final Class<? extends Annotation> scope;
        boolean active;
        Object value;

        TestContext(Class<? extends Annotation> scope, boolean active) {
            this.scope = scope;
            this.active = active;
        }

        @Override public boolean isActive() { return active; }
        @Override public Class<? extends Annotation> getScope() { return scope; }
        @Override @SuppressWarnings("unchecked")
        public <T> T get(Contextual<T> bean) { return (T) value; }

        @Override public <T> T get(Contextual<T> bean, CreationalContext<T> owner) {
            if (value == null && owner != null) value = bean.create(owner);
            return get(bean);
        }
    }

    public static class Registration implements Extension {
        final TestContext store = new TestContext(StoredScope.class, true);
        final TestContext first = new TestContext(LiveScope.class, true);
        final TestContext second = new TestContext(LiveScope.class, false);
        public void register(@Observes AfterBeanDiscovery event) {
            event.addContext(store);
            event.addContext(first);
            event.addContext(second);
        }
    }

    @Inject BeanManager manager;
    @Inject Item item;

    static Item read(byte[] data) throws IOException {
        try (var in = new ObjectInputStream(new ByteArrayInputStream(data))) {
            return (Item) in.readObject();
        } catch (ClassNotFoundException e) {
            throw new IOException(e);
        }
    }

    static Item roundTrip(Item original, boolean checkWire) throws IOException {
        var bytes = new ByteArrayOutputStream();
        try (var out = new ObjectOutputStream(bytes)) {
            out.writeObject(original);
        }
        byte[] data = bytes.toByteArray();
        Item restored = read(data);
        if (checkWire) {
            // Only the javawc HTTP runner uses this deployment-specific encoding.
            String id = "javawc:class:probe/ServletCdiExtensionSerializationProbe$Service";
            int i = 0;
            search: for (; i <= data.length - id.length(); i++) {
                for (int j = 0; j < id.length(); j++)
                    if (data[i + j] != id.charAt(j)) continue search;
                break;
            }
            if (i > data.length - id.length()) throw new AssertionError("missing proxy ID");
            data[i + id.length() - 1] = 'X';
            try {
                read(data);
                throw new AssertionError("unknown proxy ID accepted");
            } catch (InvalidObjectException expected) {}
        }
        return restored;
    }

    public String result(boolean checkWire) throws IOException {
        var contexts = manager.getExtension(Registration.class);
        item.prepare();
        Item original = (Item) contexts.store.value;
        int start = original.service.next();
        int shared = original.shared.next();
        Item restored = roundTrip(original, checkWire);
        if (restored == original || restored.sequence != original.sequence
                || restored.scratch != null || original.scratch == null
                || restored.alias != restored.service)
            throw new AssertionError("serialized bean graph");
        if (restored.service.next() != start + 1 || original.service.next() != start + 2
                || restored.shared.next() != shared + 1 || original.shared.next() != shared + 2)
            throw new AssertionError("detached proxy");
        contexts.first.active = false;
        contexts.second.active = true;
        if (restored.alias.next() != original.sequence || restored.shared.next() != shared + 3)
            throw new AssertionError("switched context");
        contexts.second.active = false;
        contexts.first.active = true;
        if (restored.service.next() != start + 3)
            throw new AssertionError("original context");
        contexts.store.value = restored;
        return "extension serialization " + restored.sequence;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result(true));
    }
}

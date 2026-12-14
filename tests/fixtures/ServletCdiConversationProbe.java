package probe;

import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.Conversation;
import jakarta.enterprise.context.NonexistentConversationException;
import jakarta.enterprise.context.ConversationScoped;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.ApplicationScoped;
import jakarta.enterprise.context.RequestScoped;
import jakarta.enterprise.context.SessionScoped;
import jakarta.enterprise.inject.Disposes;
import jakarta.enterprise.inject.Instance;
import jakarta.enterprise.inject.Produces;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.io.Serializable;

@Dependent
@WebServlet(value = "/", asyncSupported = true)
public class ServletCdiConversationProbe extends HttpServlet {
    @ConversationScoped
    public static class Counter implements Serializable {
        static int created, destroyed;
        private final int id = ++created;
        private int hits;
        public String next() { return id + ":" + ++hits; }
        @PreDestroy void close() { destroyed++; }
    }

    @Dependent public static class Child {
        static int released;
        @PreDestroy void close() { released++; }
    }
    @ApplicationScoped public static class App {
        static int created, released;
        @Inject Child child;
        private final int id = ++created;
        public int id() { return id; }
        @PreDestroy void close() { released++; }
    }
    @SessionScoped public static class User implements Serializable {
        static int created, released;
        private final int id = ++created;
        public int id() { return id; }
        @PreDestroy void close() { released++; }
    }
    public static class Product {
        static int created;
        private final int id = ++created;
        public int id() { return id; }
    }
    @Dependent public static class Maker {
        static int disposed;
        @Produces @RequestScoped Product create() { return new Product(); }
        void release(@Disposes Product product) { disposed += product.id(); }
    }
    @Inject Instance<App> apps;
    @Inject Instance<User> users;
    @Inject Instance<Product> products;
    @Inject Instance<Counter> counters;

    private String destroyBeans() {
        App app = apps.get();
        apps.destroy(app);
        if (App.created != 0) throw new AssertionError("eager creation");
        User user = users.get();
        Product product = products.get();
        String before = app.id() + "/" + user.id() + "/" + product.id() + "/" + counter.next();
        apps.destroy(app);
        users.destroy(user);
        products.destroy(product);
        counters.destroy(counters.get());
        String after = app.id() + "/" + user.id() + "/" + product.id() + "/" + counter.next();
        String closed = App.released + "/" + Child.released + "/" + User.released
                + "/" + Maker.disposed + "/" + Counter.destroyed;
        // BEGIN CDI 4
        try (var handle = apps.getHandle()) {
            if (handle.get().id() != 2) throw new AssertionError("wrong handle");
            handle.destroy();
        }
        if (App.released != 2 || Child.released != 2 || app.id() != 3)
            throw new AssertionError("handle destruction");
        // END CDI 4
        return before + " " + after + " " + closed;
    }

    @Inject Conversation conversation;
    @Inject Counter counter;

    private void checkTransient() {
        if (!conversation.isTransient() || conversation.getId() != null)
            throw new AssertionError("unexpected long-running conversation");
        try {
            conversation.end();
            throw new AssertionError("ended a transient conversation");
        } catch (IllegalStateException expected) {}
    }

    public String result(String path) {
        if (path.equals("/destroy")) return destroyBeans();
        if (path.equals("/generated")) {
            checkTransient();
            conversation.begin();
            String id = conversation.getId();
            conversation.end();
            return "generated " + (id != null && !id.isEmpty());
        }
        if (path.equals("/duplicate")) {
            checkTransient();
            try {
                conversation.begin("alpha");
                throw new AssertionError("reserved id accepted");
            } catch (IllegalArgumentException expected) {
                checkTransient();
                return "duplicate";
            }
        }
        if (path.equals("/missing")) {
            try {
                conversation.isTransient();
                throw new AssertionError("unknown id accepted");
            } catch (NonexistentConversationException expected) {
                checkTransient();
                return "missing";
            }
        }
        if (path.equals("/fresh")) {
            checkTransient();
            return "fresh " + counter.next() + "/" + Counter.destroyed;
        }
        String before = counter.next();
        if (path.equals("/start")) {
            checkTransient();
            conversation.begin("alpha");
            conversation.setTimeout(120000L);
        }
        if (conversation.isTransient() || !"alpha".equals(conversation.getId()))
            throw new AssertionError("missing conversation");
        try {
            conversation.begin();
            throw new AssertionError("began an active conversation");
        } catch (IllegalStateException expected) {}
        String state = conversation.getId() + "/" + conversation.getTimeout();
        if (path.equals("/end")) {
            conversation.end();
            checkTransient();
        }
        return path + " " + state + " " + before + "/" + counter.next() + "/" + Counter.destroyed;
    }

    @Override protected void doPost(HttpServletRequest req, HttpServletResponse res) throws IOException {
        String value = result(req.getRequestURI());
        if (!"alpha".equals(req.getParameter("cid"))) throw new AssertionError("form not retained");
        res.getWriter().println(value);
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        if (req.getRequestURI().equals("/async")) {
            result("/async");
            req.startAsync().dispatch("/resume");
            return;
        }
        res.getWriter().println(result(req.getRequestURI()));
    }
}

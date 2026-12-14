package probe;

import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.ContextNotActiveException;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.context.RequestScoped;
import jakarta.enterprise.context.control.RequestContextController;
import jakarta.inject.Inject;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet(value = "/", loadOnStartup = 1)
public class ServletCdiControlProbe extends HttpServlet {
    @RequestScoped
    public static class Counter {
        static int created;
        static int destroyed;
        private final int id = ++created;
        int hits;
        public String next() { return id + ":" + ++hits; }
        @PreDestroy void close() { destroyed++; }
    }

    @Inject RequestContextController owner;
    @Inject RequestContextController other;
    @Inject Counter counter;
    private String startup;

    private void checkInactive() {
        try {
            counter.next();
            throw new AssertionError("unexpected request scope");
        } catch (ContextNotActiveException expected) {}
        try {
            other.deactivate();
            throw new AssertionError("no context to deactivate");
        } catch (ContextNotActiveException expected) {}
    }

    @Override public void init() {
        checkInactive();
        if (owner == other || !owner.activate() || other.activate()) throw new AssertionError();
        startup = counter.next();
        other.deactivate();
        startup += "/" + counter.next();
        owner.deactivate();
        checkInactive();
        if (!other.activate()) throw new AssertionError();
        startup += "/" + counter.next();
        other.deactivate();
        startup += "/" + Counter.destroyed;
    }

    public String result() {
        if (owner.activate()) throw new AssertionError("container already owns context");
        String first = counter.next();
        owner.deactivate();
        return startup + " " + first + "/" + counter.next() + "/" + Counter.destroyed;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        res.getWriter().println(result());
    }
}
